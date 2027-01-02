//! Advances the rules directly in hand-written tests ([`Driver`]).

use omochabox::__tr as tr;
use std::fmt::Debug;

use omochabox::{RuleSet, Status};

use super::Op;
use crate::scenario::{self, Action};

type CheckFn<'a, C, S, E> = Box<dyn FnMut(Op<'_, C>, &S, &S, &[E]) -> Result<(), String> + 'a>;

/// Applies commands and steps one at a time in hand-written tests.
///
/// It holds the state and the events so far. With an invariant ([`Driver::check`]) it checks the states before and after
/// each operation, in the same form as [`super::Fuzz::check_op`], and panics if the invariant is broken.
/// To change the state directly and set up a position, use [`Driver::state_mut`], which does not check the invariant.
/// Without an invariant the state is never cloned, so it also suits long measurements with a large state.
///
/// ```ignore
/// let mut d = Driver::<Rules>::new(World::default()).check(|op, before, after, events| {
///     check::transition(op, before, after, events)
/// });
/// d.command(Command::Start { seed: 1 });
/// let events = d.steps(10);           // the events of these 10 steps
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
    /// Starts from a state.
    pub fn new(state: R::State) -> Self {
        Self {
            state: Some(state),
            events: Vec::new(),
            steps: 0,
            check: None,
            last_diag: None,
        }
    }

    /// An invariant. After each operation it receives the kind of operation ([`Op::Command`] or [`Op::Step`]), the state
    /// before, the state after and the events of the operation, and returns the reason if it is broken. The last call
    /// wins.
    pub fn check(
        mut self,
        check: impl FnMut(Op<'_, R::Command>, &R::State, &R::State, &[R::Event]) -> Result<(), String>
            + 'a,
    ) -> Self {
        self.check = Some(Box::new(check));
        self
    }

    /// Applies one command and returns its events.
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

    /// Applies one line of a script (`step`, or a command in the format of `format_command`) and returns its events.
    /// Panics if it cannot be read. Script syntax such as `repeat` is not available (run scripts with `report::run`).
    ///
    /// # Panics
    ///
    /// If the line cannot be read as a command (a script word other than `step`, an unknown command, a bad argument).
    pub fn line(&mut self, line: &str) -> &[R::Event] {
        let line = line.trim();
        if line == "step" {
            return self.step();
        }
        let command = R::parse_line(line).unwrap_or_else(|e| {
            panic!(
                "{}",
                tr!("cannot read `{line}`: {e}", "「{line}」を読めません: {e}")
            )
        });
        self.command(command)
    }

    /// Applies lines of a script in order ([`Driver::line`]) and returns the events that happened.
    ///
    /// # Panics
    ///
    /// The same as [`Driver::line`].
    pub fn lines<'l>(&mut self, lines: impl IntoIterator<Item = &'l str>) -> &[R::Event] {
        let start = self.events.len();
        for line in lines {
            self.line(line);
        }
        &self.events[start..]
    }

    /// Advances one step (`RuleSet::step`) and returns its events.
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

    /// Advances `n` steps and returns the events that happened.
    pub fn steps(&mut self, n: u64) -> &[R::Event] {
        let start = self.events.len();
        for _ in 0..n {
            self.step();
        }
        &self.events[start..]
    }

    /// Advances step by step until `done` is true, and returns the number of steps taken.
    /// If it is already true, no step is taken. As with `step until` in scripts, the limit `max` is required.
    ///
    /// ```ignore
    /// let n = d.step_until(|s| s.room == Room::Hall, 600);
    /// ```
    ///
    /// # Panics
    ///
    /// If it is still false after `max` steps.
    pub fn step_until(&mut self, mut done: impl FnMut(&R::State) -> bool, max: u64) -> u64 {
        for n in 0..max {
            if done(self.state()) {
                return n;
            }
            self.step();
        }
        assert!(
            done(self.state()),
            "{}",
            tr!(
                "the condition is still false after {max} steps (the limit of step_until)",
                "{max} ステップ進めても条件を満たしません(step_until の上限)"
            )
        );
        max
    }

    /// Runs a script and returns the events that happened. The invariant ([`Driver::check`]) is checked after every command
    /// and operation.
    ///
    /// The format is the one of [`crate::scenario`] (`@T` / `@+N` / `repeat` / `def` / `call` / `step N` / `advance` /
    /// `step until … max N`). `@T` counts [`Driver::steps_taken`] as the outer step count. `show` does nothing. After the
    /// game ends, `step N` and the fast-forward of `@T` do not advance, as in the CLI.
    /// The header (`#!from` / `#!as` and so on) is ignored: the script runs from the current state. If you need a log, use
    /// `Entry::run`.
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
    /// If the script cannot be read, a bounded advance (`step until … max N`, `advance`) exceeds its limit, or `advance` /
    /// `step until` is used although the rule set does not declare the `status` / `clock` it needs.
    pub fn script(&mut self, source: &str) -> &[R::Event] {
        let lines = scenario::parse::<R>(source).unwrap_or_else(|e| {
            panic!(
                "{}",
                tr!("cannot read the script: {e}", "台本を読めません: {e}")
            )
        });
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
                        "{}",
                        tr!(
                            "line {number}: advance needs #[rule(status)]",
                            "{number}行目: advance には #[rule(status)] が要ります"
                        )
                    );
                    self.until_or_panic(number, |s| !running(s), crate::progress::ADVANCE_LIMIT);
                }
                Action::StepUntilFinished(max) => {
                    assert!(
                        R::HAS_STATUS,
                        "{}",
                        tr!(
                            "line {number}: step until needs #[rule(status)]",
                            "{number}行目: step until には #[rule(status)] が要ります"
                        )
                    );
                    self.until_or_panic(number, |s| R::status(s).is_finished(), max);
                }
                Action::StepUntilAwaiting(max) => {
                    assert!(
                        R::HAS_STATUS,
                        "{}",
                        tr!(
                            "line {number}: step until needs #[rule(status)]",
                            "{number}行目: step until には #[rule(status)] が要ります"
                        )
                    );
                    self.until_or_panic(number, |s| !running(s), max);
                }
                Action::StepUntilClock { clock, max } => {
                    assert!(
                        R::HAS_STATUS && R::HAS_CLOCK,
                        "{}", tr!("line {number}: step until clock needs #[rule(status)] and #[rule(clock)]", "{number}行目: step until clock には #[rule(status)] と #[rule(clock)] が要ります"
                    ));
                    let reached =
                        |s: &R::State| !running(s) || R::clock(s).is_some_and(|c| c >= clock);
                    self.until_or_panic(number, reached, max);
                }
            }
        }
        &self.events[start..]
    }

    /// `step_until` with the line number of a script.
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
            "{}", tr!("line {number}: the condition to stop is still false after {max} steps (max exceeded)", "{number}行目: {max} ステップ進めても止まる条件になりません(max を超えました)"
        ));
    }

    /// The current state.
    #[allow(clippy::missing_panics_doc)] // 状態は常にある(操作の間だけ取り出す)
    pub fn state(&self) -> &R::State {
        self.state.as_ref().expect("the state is always present")
    }

    /// Changes the current state directly (to set up a position; the invariant is not checked).
    #[allow(clippy::missing_panics_doc)] // 状態は常にある(操作の間だけ取り出す)
    pub fn state_mut(&mut self) -> &mut R::State {
        self.state.as_mut().expect("the state is always present")
    }

    /// The diagnostic value of the last command (`diag` of `Traced`). `None` if no command has been applied yet.
    /// For commands that do not return `Traced`, it is `Diag::default()`.
    pub fn last_diag(&self) -> Option<&R::Diag> {
        self.last_diag.as_ref()
    }

    /// The events so far, oldest first.
    pub fn events(&self) -> &[R::Event] {
        &self.events
    }

    /// Takes out the events so far, leaving none.
    pub fn take_events(&mut self) -> Vec<R::Event> {
        std::mem::take(&mut self.events)
    }

    /// The number of steps taken.
    pub fn steps_taken(&self) -> u64 {
        self.steps
    }

    /// Ends and returns the state.
    pub fn into_state(mut self) -> R::State {
        self.take()
    }

    fn take(&mut self) -> R::State {
        self.state.take().expect("the state is always present")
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
                panic!("{}", tr!("the invariant is broken: {message}\noperation={label}\nstate before: {before:?}", "不変条件が崩れました: {message}\n操作={label}\n直前の状態: {before:?}"));
            }
        }
    }
}
