//! 手書きのテストでルールを直接進める進め役([`Driver`])。

use std::fmt::Debug;

use omochabox::{RuleSet, Status};

use super::Op;
use crate::scenario::{self, Action};

type CheckFn<'a, C, S, E> = Box<dyn FnMut(Op<'_, C>, &S, &S, &[E]) -> Result<(), String> + 'a>;

/// 手書きのテストで、コマンドとステップを1つずつ当てて進める進め役。
///
/// 状態と、それまでに起きたイベントを持つ。不変条件([`Driver::check`])を渡すと、
/// [`super::Fuzz::check_op`] と同じ形で、操作のたびに前後の状態を確かめる(崩れたら panic)。
/// 局面を作るために状態を直接書き換えるときは [`Driver::state_mut`] を使う。このときは不変条件を確かめない。
/// 不変条件を渡さなければ状態を複製しないので、大きな状態を長く進める計測にも使える。
///
/// ```ignore
/// let mut d = Driver::<Rules>::new(World::default()).check(|op, before, after, events| {
///     check::transition(op, before, after, events)
/// });
/// d.command(Command::Start { seed: 1 });
/// let events = d.steps(10);           // この10ステップで起きたイベント
/// assert!(events.iter().any(|e| matches!(e, Event::Spawned { .. })));
/// assert_eq!(d.state().tick, 10);
/// ```
pub struct Driver<'a, R: RuleSet> {
    state: Option<R::State>,
    events: Vec<R::Event>,
    steps: u64,
    check: Option<CheckFn<'a, R::Command, R::State, R::Event>>,
    last_diag: Option<R::Diag>,
}

impl<'a, R> Driver<'a, R>
where
    R: RuleSet,
    R::State: Clone + Debug,
{
    /// 状態から始める。
    pub fn new(state: R::State) -> Self {
        Self {
            state: Some(state),
            events: Vec::new(),
            steps: 0,
            check: None,
            last_diag: None,
        }
    }

    /// 不変条件。操作のたびに、直前の操作の種類([`Op::Command`] か [`Op::Step`])・前の状態・後の状態・
    /// その操作で起きたイベントを受け取り、崩れていたら理由を返す。後に呼んだほうが有効。
    pub fn check(
        mut self,
        check: impl FnMut(Op<'_, R::Command>, &R::State, &R::State, &[R::Event]) -> Result<(), String>
            + 'a,
    ) -> Self {
        self.check = Some(Box::new(check));
        self
    }

    /// コマンドを1つ当て、そのコマンドで起きたイベントを返す。
    pub fn command(&mut self, command: R::Command) -> &[R::Event] {
        let state = self.take();
        if self.check.is_none() {
            let traced = R::handle_traced(state, command);
            self.last_diag = Some(traced.diag);
            return self.put(traced.outcome);
        }
        let label = format!("{command:?}");
        let traced = R::handle_traced(state.clone(), command.clone());
        self.last_diag = Some(traced.diag);
        let out = traced.outcome;
        self.verify(
            Op::Command(&command),
            &label,
            &state,
            &out.state,
            &out.events,
        );
        self.put(out)
    }

    /// 台本の1行(`step` か、`format_command` の書式のコマンド)を当て、起きたイベントを返す。
    /// 読めなければ panic する。`repeat` などの台本の構文は使えない(台本は `report::run` で流す)。
    ///
    /// # Panics
    ///
    /// 行をコマンドとして読めないとき(`step` 以外の台本の語・知らないコマンド・引数の誤り)。
    pub fn line(&mut self, line: &str) -> &[R::Event] {
        let line = line.trim();
        if line == "step" {
            return self.step();
        }
        let command = R::parse_line(line).unwrap_or_else(|e| panic!("「{line}」を読めません: {e}"));
        self.command(command)
    }

    /// 台本の行を順に当て([`Driver::line`])、その間に起きたイベントを返す。
    ///
    /// # Panics
    ///
    /// [`Driver::line`] と同じ。
    pub fn lines<'l>(&mut self, lines: impl IntoIterator<Item = &'l str>) -> &[R::Event] {
        let start = self.events.len();
        for line in lines {
            self.line(line);
        }
        &self.events[start..]
    }

    /// 1ステップ進め(`RuleSet::step`)、そのステップで起きたイベントを返す。
    pub fn step(&mut self) -> &[R::Event] {
        let state = self.take();
        self.steps += 1;
        if self.check.is_none() {
            let out = R::step(state);
            return self.put(out);
        }
        let out = R::step(state.clone());
        let label = format!("step({})", self.steps);
        self.verify(Op::Step, &label, &state, &out.state, &out.events);
        self.put(out)
    }

    /// `n` ステップ進め、その間に起きたイベントを返す。
    pub fn steps(&mut self, n: u64) -> &[R::Event] {
        let start = self.events.len();
        for _ in 0..n {
            self.step();
        }
        &self.events[start..]
    }

    /// 条件 `done` を満たすまで1ステップずつ進め、進めたステップ数を返す。
    /// 今すでに満たしていれば進めない。台本の `step until` と同じく、上限 `max` は必須。
    ///
    /// ```ignore
    /// let n = d.step_until(|s| s.room == Room::Hall, 600);
    /// ```
    ///
    /// # Panics
    ///
    /// `max` ステップ進めても満たさないとき。
    pub fn step_until(&mut self, mut done: impl FnMut(&R::State) -> bool, max: u64) -> u64 {
        for n in 0..max {
            if done(self.state()) {
                return n;
            }
            self.step();
        }
        assert!(
            done(self.state()),
            "{max} ステップ進めても条件を満たしません(step_until の上限)"
        );
        max
    }

    /// 台本を流し、その間に起きたイベントを返す。コマンドと操作のたびに不変条件([`Driver::check`])を確かめる。
    ///
    /// 台本の書式は [`crate::scenario`] と同じ(`@T` / `@+N` / `repeat` / `def` / `call` / `step N` / `advance` /
    /// `step until … max N`)。`@T` は [`Driver::steps_taken`] を外周のステップ数として数える。`show` は何もしない。
    /// 決着の後の `step N` と `@T` の早送りは、CLI と同じく進めない。
    /// 先頭の指定(`#!from` / `#!as` など)は使わず、今の状態から流す。ログが要るなら `Entry::run` で流す。
    ///
    /// ```ignore
    /// let source = std::fs::read_to_string("scenarios/journey.scn")?;
    /// let mut d = Driver::<Rules>::new(Keep::default()).check(check_strict);
    /// d.script(&source);
    /// assert_eq!(d.state().ending, Some(Ending::Good));
    /// ```
    ///
    /// # Panics
    ///
    /// 台本を読めないとき、上限つきの進め(`step until … max N`・`advance`)が上限を超えたとき、
    /// `advance` / `step until` をルール集合が宣言していない `status` / `clock` で使ったとき。
    pub fn script(&mut self, source: &str) -> &[R::Event] {
        let lines =
            scenario::parse::<R>(source).unwrap_or_else(|e| panic!("台本を読めません: {e}"));
        let start = self.events.len();
        let finished = |s: &R::State| R::HAS_STATUS && R::status(s).is_finished();
        for line in lines {
            if let Some(at) = line.at {
                while self.steps < at && !finished(self.state()) {
                    self.step();
                }
            }
            let number = line.number;
            let running = |s: &R::State| R::status(s) == Status::Running;
            match line.action {
                Action::Command(command) => {
                    self.command(command);
                }
                Action::Step(n) => {
                    for _ in 0..n {
                        if finished(self.state()) {
                            break;
                        }
                        self.step();
                    }
                }
                Action::Show => {}
                Action::Advance => {
                    assert!(
                        R::HAS_STATUS,
                        "{number}行目: advance には #[rule(status)] が要ります"
                    );
                    self.until_or_panic(number, |s| !running(s), crate::progress::ADVANCE_LIMIT);
                }
                Action::StepUntilFinished(max) => {
                    assert!(
                        R::HAS_STATUS,
                        "{number}行目: step until には #[rule(status)] が要ります"
                    );
                    self.until_or_panic(number, |s| R::status(s).is_finished(), max);
                }
                Action::StepUntilAwaiting(max) => {
                    assert!(
                        R::HAS_STATUS,
                        "{number}行目: step until には #[rule(status)] が要ります"
                    );
                    self.until_or_panic(number, |s| !running(s), max);
                }
                Action::StepUntilClock { clock, max } => {
                    assert!(
                        R::HAS_STATUS && R::HAS_CLOCK,
                        "{number}行目: step until clock には #[rule(status)] と #[rule(clock)] が要ります"
                    );
                    let reached =
                        |s: &R::State| !running(s) || R::clock(s).is_some_and(|c| c >= clock);
                    self.until_or_panic(number, reached, max);
                }
            }
        }
        &self.events[start..]
    }

    /// `step_until` の、台本の行番号つきの版。
    fn until_or_panic(&mut self, number: usize, done: impl FnMut(&R::State) -> bool, max: u64) {
        let mut done = done;
        for _ in 0..max {
            if done(self.state()) {
                return;
            }
            self.step();
        }
        assert!(
            done(self.state()),
            "{number}行目: {max} ステップ進めても止まる条件になりません(max を超えました)"
        );
    }

    /// 今の状態。
    #[allow(clippy::missing_panics_doc)] // 状態は常にある(操作の間だけ取り出す)
    pub fn state(&self) -> &R::State {
        self.state.as_ref().expect("状態は常にある")
    }

    /// 今の状態を直接書き換える(局面づくり用。不変条件は確かめない)。
    #[allow(clippy::missing_panics_doc)] // 状態は常にある(操作の間だけ取り出す)
    pub fn state_mut(&mut self) -> &mut R::State {
        self.state.as_mut().expect("状態は常にある")
    }

    /// 最後に当てたコマンドの診断値(`Traced` の `diag`)。まだコマンドを当てていなければ `None`。
    /// `Traced` を返さないコマンドは `Diag::default()`。
    pub fn last_diag(&self) -> Option<&R::Diag> {
        self.last_diag.as_ref()
    }

    /// これまでに起きたイベント(古い順)。
    pub fn events(&self) -> &[R::Event] {
        &self.events
    }

    /// これまでに起きたイベントを取り出し、空にする。
    pub fn take_events(&mut self) -> Vec<R::Event> {
        std::mem::take(&mut self.events)
    }

    /// 進めたステップ数。
    pub fn steps_taken(&self) -> u64 {
        self.steps
    }

    /// 状態を取り出して終える。
    pub fn into_state(mut self) -> R::State {
        self.take()
    }

    fn take(&mut self) -> R::State {
        self.state.take().expect("状態は常にある")
    }

    fn put(&mut self, out: omochabox::Outcome<R::State, R::Event>) -> &[R::Event] {
        self.state = Some(out.state);
        let start = self.events.len();
        self.events.extend(out.events);
        &self.events[start..]
    }

    fn verify(
        &mut self,
        op: Op<'_, R::Command>,
        label: &str,
        before: &R::State,
        after: &R::State,
        events: &[R::Event],
    ) {
        if let Some(check) = &mut self.check {
            if let Err(message) = check(op, before, after, events) {
                panic!("不変条件が崩れました: {message}\n操作={label}\n直前の状態: {before:?}");
            }
        }
    }
}
