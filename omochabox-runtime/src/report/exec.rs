//! Runs a script and turns it into log records.

use omochabox::{__pick as pick, __tr as tr};
use omochabox::{RuleSet, Seen, Status};

use super::narrate::{CommandOf, EventOf, Narrate, StateOf};
use super::record::{At, Block, Record};
use super::render::{jsonl, text};
use super::Format;
use crate::progress::{advance_by, ADVANCE_LIMIT};
use crate::runtime::Runtime;
use crate::scenario::{header, parse, Action, Line, ScenarioError};

type StatusFn<N> = fn(&StateOf<N>) -> Status;

/// Events, commands and the state as a role sees them. `run_as` builds it from `Visibility`.
pub(crate) struct Lens<'a, N: Narrate> {
    pub(super) event: &'a dyn Fn(&EventOf<N>) -> Seen<EventOf<N>>,
    pub(super) command: &'a dyn Fn(&CommandOf<N>) -> Seen<CommandOf<N>>,
    pub(super) state: &'a dyn Fn(&StateOf<N>) -> Vec<String>,
}

type MinorFn<N> = fn(&EventOf<N>, &StateOf<N>) -> bool;

/// Which events go into the log: what the role sees, and whether minor events are left out (`#!quiet`).
pub(crate) struct Eye<'a, 'b, N: Narrate> {
    lens: Option<&'a Lens<'b, N>>,
    minor: Option<MinorFn<N>>,
    /// Whether to record the `Debug` output of events too (only jsonl uses it)
    debug: bool,
}

impl<N: Narrate> Clone for Eye<'_, '_, N> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<N: Narrate> Copy for Eye<'_, '_, N> {}

impl<N: Narrate> Eye<'_, '_, N> {
    /// How to show an event (`Hidden` if it is left out)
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

/// Whether there is at least one event to show this viewer (according to the role and `#!quiet`).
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

/// For rule sets that do not declare a status or a clock, rejects the lines that read them when the script is read,
/// before running anything.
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
                pick!(
                    "#[rule(status)] and #[rule(clock)]",
                    "#[rule(status)] と #[rule(clock)] で進行の状態と時計"
                )
            } else {
                pick!("#[rule(status)]", "#[rule(status)] で進行の状態")
            };
            return Err(ScenarioError {
                line: line.number,
                message: tr!(
                    "`{word}` needs a rule set that declares {needs}",
                    "{word} は、{needs}を宣言したルール集合でだけ使えます"
                ),
            });
        }
    }
    Ok(())
}

/// Runs a script line by line and collects log records.
struct Exec<'a, 'b, N: Narrate, B> {
    runtime: B,
    status: Option<StatusFn<N>>,
    clock: Option<ClockFn<N>>,
    eye: Eye<'a, 'b, N>,
    format: Format,
    records: Vec<Record>,
    /// Whether the end of the game is already in the log
    reported: bool,
}

impl<N: Narrate, B: Runtime<N::Rules>> Exec<'_, '_, N, B>
where
    EventOf<N>: std::fmt::Debug,
{
    /// The current step count and in-game time (the heading of a log line).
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

    /// Runs one line: first the fast-forward of `@T`, then the operation, then the record of the ending.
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

    /// Advances one step. A step where nothing (visible) happens gets no heading, as with `advance`.
    fn step_once(&mut self, line: usize) {
        let events = self.runtime.step();
        self.record_step(line, &events);
    }

    /// Records the heading and events of a step (only if there is something to show).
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

    /// A command line of the script.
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

    /// `step until …` in a script: advances up to `max` steps until `stop` is true, recording only the steps where
    /// something happened. If it is true from the start, no step is taken. Returns `false` if it is still false after
    /// `max` steps.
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
            message: tr!(
                "still not finished after {max} steps (max exceeded)",
                "{max} ステップ進めても決着しません(max を超えました)"
            ),
        })
    }

    fn step_until_awaiting(&mut self, n: usize, max: u64) -> Result<(), ScenarioError> {
        let status = self.status.expect("rejected when the script was read");
        if self.step_until(n, max, |e| status(e.runtime.state()) != Status::Running) {
            return Ok(());
        }
        Err(ScenarioError {
            line: n,
            message: tr!(
                "still neither awaiting input nor finished after {max} steps (max exceeded)",
                "{max} ステップ進めても入力待ちにも決着にもなりません(max を超えました)"
            ),
        })
    }

    fn step_until_clock(&mut self, n: usize, t: u64, max: u64) -> Result<(), ScenarioError> {
        let (Some(status), Some(clock)) = (self.status, self.clock) else {
            unreachable!("rejected when the script was read");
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
            message: tr!(
                "after {max} steps, the clock has not reached {t} and the game is neither awaiting input nor finished (max exceeded)", "{max} ステップ進めても時刻 {t} にも入力待ちにも決着にもなりません(max を超えました)"
            ),
        })
    }

    /// `show` in a script: displays the state (as the role sees it, if there is a display for that).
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

    /// `advance` in a script: runs until input is needed or the game ends, recording only the steps where something
    /// happened.
    fn advance(
        &mut self,
        n: usize,
        iteration: Option<(u64, u64)>,
        text: String,
    ) -> Result<(), ScenarioError> {
        let status = self.status.expect("rejected when the script was read");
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

    /// If the game is over and that is not in the log yet, records the result once.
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
