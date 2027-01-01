//! 台本を実行して、ログのレコードにする。

use omochabox::{RuleSet, Seen, Status};

use super::narrate::{CommandOf, EventOf, Narrate, StateOf};
use super::record::{At, Block, Record};
use super::render::{jsonl, text};
use super::Format;
use crate::progress::{advance_by, ADVANCE_LIMIT};
use crate::runtime::Runtime;
use crate::scenario::{header, parse, Action, Line, ScenarioError};

type StatusFn<N> = fn(&StateOf<N>) -> Status;

/// 役割から見たイベント・コマンド・状態。`run_as` が `Visibility` から作る。
pub(crate) struct Lens<'a, N: Narrate> {
    pub(super) event: &'a dyn Fn(&EventOf<N>) -> Seen<EventOf<N>>,
    pub(super) command: &'a dyn Fn(&CommandOf<N>) -> Seen<CommandOf<N>>,
    pub(super) state: &'a dyn Fn(&StateOf<N>) -> Vec<String>,
}

type MinorFn<N> = fn(&EventOf<N>, &StateOf<N>) -> bool;

/// ログに出すイベントの選び方: 役割の見え方と、細かい出来事を省くか(`#!quiet`)。
pub(crate) struct Eye<'a, 'b, N: Narrate> {
    lens: Option<&'a Lens<'b, N>>,
    minor: Option<MinorFn<N>>,
    /// イベントの `Debug` 表記も記録するか(jsonl だけが使う)
    debug: bool,
}

impl<N: Narrate> Clone for Eye<'_, '_, N> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<N: Narrate> Copy for Eye<'_, '_, N> {}

impl<N: Narrate> Eye<'_, '_, N> {
    /// イベントをどう見せるか(省くなら `Hidden`)
    fn see(&self, e: &EventOf<N>, state: &StateOf<N>) -> Seen<EventOf<N>> {
        if self.minor.is_some_and(|f| f(e, state)) {
            return Seen::Hidden;
        }
        match self.lens {
            None => Seen::Same,
            Some(l) => (l.event)(e),
        }
    }
}

/// この見る人に見せるイベントが1つでもあるか(役割と `#!quiet` で判定)。
fn any_visible<N: Narrate>(eye: Eye<'_, '_, N>, state: &StateOf<N>, events: &[EventOf<N>]) -> bool {
    events
        .iter()
        .any(|e| !matches!(eye.see(e, state), Seen::Hidden))
}
type ClockFn<N> = fn(&StateOf<N>) -> Option<u64>;

pub(super) fn run_inner<N: Narrate, B: Runtime<N::Rules>>(
    source: &str,
    runtime: B,
    format: Format,
    lens: Option<&Lens<'_, N>>,
) -> Result<String, ScenarioError>
where
    EventOf<N>: std::fmt::Debug,
{
    let status: Option<StatusFn<N>> =
        <N::Rules as RuleSet>::HAS_STATUS.then_some(<N::Rules as RuleSet>::status);
    let lines = parse::<N::Rules>(source)?;
    let eye = Eye::<N> {
        lens,
        minor: header(source)?.quiet.then_some(N::minor as MinorFn<N>),
        debug: format == Format::JsonLines,
    };
    check_declared::<N>(&lines, status.is_some())?;
    let mut exec = Exec {
        runtime,
        status,
        clock: Some(<N::Rules as RuleSet>::clock),
        eye,
        format,
        records: Vec::new(),
        reported: false,
    };
    let mut blocks = Vec::new();
    for line in lines {
        let (number, iteration) = (line.number, line.iteration);
        let start = exec.records.len();
        exec.run_line(line)?;
        blocks.push(Block {
            line: number,
            iteration,
            range: start..exec.records.len(),
        });
    }
    Ok(match format {
        Format::Text | Format::Brief => text::<N>(&exec.records, &blocks),
        Format::JsonLines => jsonl(&exec.records),
    })
}

/// 進行の状態・時計を宣言していないルール集合では、それを読む行は読み込みのときに断る(何も実行しない)。
fn check_declared<N: Narrate>(
    lines: &[Line<CommandOf<N>>],
    has_status: bool,
) -> Result<(), ScenarioError> {
    let has_clock = <N::Rules as RuleSet>::HAS_CLOCK;
    for line in lines {
        let (word, missing) = match line.action {
            Action::StepUntilFinished(_) => ("step until finished", !has_status),
            Action::StepUntilAwaiting(_) => ("step until awaiting", !has_status),
            Action::Advance => ("advance", !has_status),
            Action::StepUntilClock { .. } => ("step until clock", !has_status || !has_clock),
            _ => continue,
        };
        if missing {
            let needs = if matches!(line.action, Action::StepUntilClock { .. }) {
                "#[rule(status)] と #[rule(clock)] で進行の状態と時計"
            } else {
                "#[rule(status)] で進行の状態"
            };
            return Err(ScenarioError {
                line: line.number,
                message: format!("{word} は、{needs}を宣言したルール集合でだけ使えます"),
            });
        }
    }
    Ok(())
}

/// 台本を1行ずつ実行し、ログのレコードを積む。
struct Exec<'a, 'b, N: Narrate, B> {
    runtime: B,
    status: Option<StatusFn<N>>,
    clock: Option<ClockFn<N>>,
    eye: Eye<'a, 'b, N>,
    format: Format,
    records: Vec<Record>,
    /// 決着をログに出したか
    reported: bool,
}

impl<N: Narrate, B: Runtime<N::Rules>> Exec<'_, '_, N, B>
where
    EventOf<N>: std::fmt::Debug,
{
    /// 今のステップ数とゲームの時刻(ログの見出し)。
    fn at(&self) -> At {
        At {
            tick: self.runtime.tick(),
            clock: self.clock.and_then(|f| f(self.runtime.state())),
        }
    }

    fn finished(&self) -> bool {
        self.status
            .is_some_and(|f| f(self.runtime.state()).is_finished())
    }

    /// 1行を実行する。`@T` の早送り → 操作 → 決着の記録の順。
    fn run_line(&mut self, line: Line<CommandOf<N>>) -> Result<(), ScenarioError> {
        let n = line.number;
        if let Some(t) = line.at {
            // `@T` までの早送り。何か起きたステップだけ記録する。決着したら止める
            while self.runtime.tick() < t && !self.finished() {
                self.step_once(n);
            }
        }
        // `@T` の早送りの途中で決着していたら、その行の操作より先に結果を出す
        self.note_finished(n);
        match line.action {
            Action::Command(command) => self.command(n, line.iteration, line.text, command),
            Action::Step(count) => {
                for _ in 0..count {
                    if self.finished() {
                        break;
                    }
                    self.step_once(n);
                }
            }
            Action::StepUntilFinished(max) => self.step_until_finished(n, max)?,
            Action::StepUntilAwaiting(max) => self.step_until_awaiting(n, max)?,
            Action::StepUntilClock { clock, max } => self.step_until_clock(n, clock, max)?,
            Action::Show => self.show(n, line.iteration, line.text),
            Action::Advance => self.advance(n, line.iteration, line.text)?,
        }
        self.note_finished(n);
        Ok(())
    }

    /// 1ステップ進める。何も(見せるものが)起きなかったステップは見出しも出さない(`advance` と同じ)。
    fn step_once(&mut self, line: usize) {
        let events = self.runtime.step();
        self.record_step(line, &events);
    }

    /// 進めたステップの見出しとイベントを記録する(見せるものがあるときだけ)。
    fn record_step(&mut self, line: usize, events: &[EventOf<N>]) {
        if any_visible::<N>(self.eye, self.runtime.state(), events) {
            let at = self.at();
            self.records.push(Record::Step { at });
            push_events::<N>(
                &mut self.records,
                line,
                at,
                self.runtime.state(),
                events,
                self.eye,
            );
        }
    }

    /// 台本のコマンドの行。
    fn command(
        &mut self,
        n: usize,
        iteration: Option<(u64, u64)>,
        line_text: String,
        command: CommandOf<N>,
    ) {
        let lens = self.eye.lens;
        // 仕込みのコマンドから出たイベントは、役割には見せない(審判だけ)
        let staged = lens.is_some() && <N::Rules as RuleSet>::is_staging(&command);
        // 役割から見えない操作の行は出さない(仕込みなど)。伏せた形があればそれを出す
        let text = match lens.map(|l| (l.command)(&command)) {
            None | Some(Seen::Same) => Some(line_text),
            Some(Seen::Hidden) => None,
            Some(Seen::Other(other)) => Some(N::Rules::format_command(&other)),
        };
        let shown = text.is_some();
        if let Some(text) = text {
            self.records.push(Record::Command {
                line: n,
                at: self.at(),
                text,
                iteration,
            });
        }
        let mut events = self.runtime.command(command);
        if staged {
            events.clear();
        }
        let visible = any_visible::<N>(self.eye, self.runtime.state(), &events);
        if shown && self.format == Format::Brief && !visible {
            self.records.pop(); // 何も起きなかった操作の行は出さない
        }
        if !shown && visible {
            // 操作の行は見えないが結果は見える(伏せた `table` の行など)。見出しだけ出す
            self.records.push(Record::Step { at: self.at() });
        }
        let at = self.at();
        push_events::<N>(
            &mut self.records,
            n,
            at,
            self.runtime.state(),
            &events,
            self.eye,
        );
    }

    /// 台本の `step until …`: `stop` が真になるまで最大 `max` ステップ進める。何か起きたステップだけ記録する。
    /// 始めから真なら1ステップも進めない。`max` 進めても偽なら `false`。
    fn step_until(&mut self, line: usize, max: u64, stop: impl Fn(&Self) -> bool) -> bool {
        for _ in 0..max {
            if stop(self) {
                return true;
            }
            self.step_once(line);
        }
        stop(self)
    }

    fn step_until_finished(&mut self, n: usize, max: u64) -> Result<(), ScenarioError> {
        if self.step_until(n, max, Self::finished) {
            return Ok(());
        }
        Err(ScenarioError {
            line: n,
            message: format!("{max} ステップ進めても決着しません(max を超えました)"),
        })
    }

    fn step_until_awaiting(&mut self, n: usize, max: u64) -> Result<(), ScenarioError> {
        let status = self.status.expect("読み込みのときに断っている");
        if self.step_until(n, max, |e| status(e.runtime.state()) != Status::Running) {
            return Ok(());
        }
        Err(ScenarioError {
            line: n,
            message: format!(
                "{max} ステップ進めても入力待ちにも決着にもなりません(max を超えました)"
            ),
        })
    }

    fn step_until_clock(&mut self, n: usize, t: u64, max: u64) -> Result<(), ScenarioError> {
        let (Some(status), Some(clock)) = (self.status, self.clock) else {
            unreachable!("読み込みのときに断っている");
        };
        // 入力待ちでも止める(時計の止まる入力待ちの間に max まで空回りしないため)
        let stopped = |e: &Self| {
            let state = e.runtime.state();
            status(state) != Status::Running || clock(state).is_some_and(|c| c >= t)
        };
        if self.step_until(n, max, stopped) {
            return Ok(());
        }
        Err(ScenarioError {
            line: n,
            message: format!(
                "{max} ステップ進めても時刻 {t} にも入力待ちにも決着にもなりません(max を超えました)"
            ),
        })
    }

    /// 台本の `show`: 状態の表示(役割から見た表示があればそれ)。
    fn show(&mut self, n: usize, iteration: Option<(u64, u64)>, text: String) {
        let at = self.at();
        self.records.push(Record::Command {
            line: n,
            at,
            text,
            iteration,
        });
        let lines = match self.eye.lens {
            Some(l) => (l.state)(self.runtime.state()),
            None => N::state(self.runtime.state()),
        };
        for text in lines {
            self.records.push(Record::State { line: n, at, text });
        }
    }

    /// 台本の `advance`: 入力待ちか決着まで進める。何か起きたステップだけ記録する。
    fn advance(
        &mut self,
        n: usize,
        iteration: Option<(u64, u64)>,
        text: String,
    ) -> Result<(), ScenarioError> {
        let status = self.status.expect("読み込みのときに断っている");
        self.records.push(Record::Command {
            line: n,
            at: self.at(),
            text,
            iteration,
        });
        let (clock, eye, records) = (self.clock, self.eye, &mut self.records);
        advance_by::<N::Rules, B>(&mut self.runtime, status, ADVANCE_LIMIT, |rt, events| {
            if any_visible::<N>(eye, rt.state(), events) {
                let at = At {
                    tick: rt.tick(),
                    clock: clock.and_then(|f| f(rt.state())),
                };
                records.push(Record::Step { at });
                push_events::<N>(records, n, at, rt.state(), events, eye);
            }
        })
        .map(|_| ())
        .map_err(|e| ScenarioError {
            line: n,
            message: e.to_string(),
        })
    }

    /// 決着していて、まだログに出していなければ、結果を1度だけ記録する。
    fn note_finished(&mut self, line: usize) {
        if self.reported {
            return;
        }
        if let Some(f) = self.status {
            let status = f(self.runtime.state());
            if status.is_finished() {
                self.reported = true;
                let at = self.at();
                self.records.push(Record::Finished { line, at, status });
            }
        }
    }
}

fn push_events<N: Narrate>(
    records: &mut Vec<Record>,
    line: usize,
    at: At,
    state: &StateOf<N>,
    events: &[EventOf<N>],
    eye: Eye<'_, '_, N>,
) where
    EventOf<N>: std::fmt::Debug,
{
    let mut push = |e: &EventOf<N>| {
        records.push(Record::Event {
            line,
            at,
            text: N::event_in(e, state),
            debug: eye.debug.then(|| format!("{e:?}")),
        });
    };
    for e in events {
        match eye.see(e, state) {
            Seen::Same => push(e),
            Seen::Hidden => {}
            Seen::Other(other) => push(&other),
        }
    }
}
