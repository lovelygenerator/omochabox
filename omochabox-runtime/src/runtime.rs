//! The part that runs the rules (the runtime), kept behind an adapter so that it can be swapped.
//!
//! Everything around it (running scripts, the CLI, rendering) uses only the `Runtime` trait.
//! Neither the rules (`RuleSet`) nor the outside know where or how the state is stored.
//!
//! The implementations so far:
//!   - `ValueRuntime`: holds the state as one value (the standard one)
//!   - `Recorded`: wraps another runtime and records the commands with their ticks (for replay)
//!
//! The runtime always owns the state as a value. A bridge to an ECS or an engine (such as Bevy) lives in its own
//! crate, wraps a runtime, and builds a copy for display (a projection) on the ECS side from the state and events.
//! The ECS never writes the state directly: commands are the only way in, for the sake of determinism and replay.
//! That is why `state()` can simply return a reference. If a runtime that cannot return one appears, the return type
//! will become an associated type (`Deref<Target = State>`).

use crate::sync::Snapshot;
use omochabox::RuleSet;

/// The adapter that runs rules and stores the state.
pub trait Runtime<R: RuleSet> {
    /// Applies a command.
    fn command(&mut self, command: R::Command) -> Vec<R::Event>;
    /// Advances one step (one turn or one tick).
    fn step(&mut self) -> Vec<R::Event>;
    /// The number of steps so far.
    fn tick(&self) -> u64;
    /// The current state (read-only).
    fn state(&self) -> &R::State;
}

/// A runtime that holds the state as one value.
pub struct ValueRuntime<R: RuleSet> {
    state: Option<R::State>,
    tick: u64,
}

impl<R: RuleSet> ValueRuntime<R> {
    /// Creates a runtime from a state. The step count starts at 0
    pub fn from_state(state: R::State) -> Self {
        Self {
            state: Some(state),
            tick: 0,
        }
    }

    /// Takes a copy of the current state and tick.
    pub fn snapshot(&self) -> Snapshot<R::State>
    where
        R::State: Clone,
    {
        Snapshot {
            tick: self.tick,
            state: self.state().clone(),
        }
    }

    /// Resumes from a snapshot (rolling back, joining late).
    pub fn from_snapshot(snapshot: Snapshot<R::State>) -> Self {
        Self {
            state: Some(snapshot.state),
            tick: snapshot.tick,
        }
    }

    fn apply(
        &mut self,
        rule: impl FnOnce(R::State) -> omochabox::Outcome<R::State, R::Event>,
    ) -> Vec<R::Event> {
        let out = rule(self.state.take().expect("the state is always present"));
        self.state = Some(out.state);
        out.events
    }
}

impl<R: RuleSet> Default for ValueRuntime<R>
where
    R::State: Default,
{
    fn default() -> Self {
        Self::from_state(R::State::default())
    }
}

impl<R: RuleSet> Runtime<R> for ValueRuntime<R> {
    fn command(&mut self, command: R::Command) -> Vec<R::Event> {
        self.apply(|s| R::handle(s, command))
    }

    fn step(&mut self) -> Vec<R::Event> {
        let events = self.apply(R::step);
        self.tick += 1;
        events
    }

    fn tick(&self) -> u64 {
        self.tick
    }

    fn state(&self) -> &R::State {
        self.state.as_ref().expect("the state is always present")
    }
}

/// Wraps another runtime and records each command together with the step at which it was given.
/// Rules are deterministic, so this record alone reproduces the result (replay, bug reports, lockstep play).
pub struct Recorded<R: RuleSet, B> {
    inner: B,
    log: Vec<(u64, R::Command)>,
}

impl<R: RuleSet, B: Runtime<R>> Recorded<R, B> {
    /// Wraps `inner`. The record starts empty
    pub fn new(inner: B) -> Self {
        Self {
            inner,
            log: Vec::new(),
        }
    }

    /// The commands given so far, each with the step count at that moment
    pub fn log(&self) -> &[(u64, R::Command)] {
        &self.log
    }
}

impl<R: RuleSet, B: Runtime<R>> Runtime<R> for Recorded<R, B> {
    fn command(&mut self, command: R::Command) -> Vec<R::Event> {
        self.log.push((self.inner.tick(), command.clone()));
        self.inner.command(command)
    }

    fn step(&mut self) -> Vec<R::Event> {
        self.inner.step()
    }

    fn tick(&self) -> u64 {
        self.inner.tick()
    }

    fn state(&self) -> &R::State {
        self.inner.state()
    }
}

/// Replays recorded commands on another runtime, up to step `until`.
pub fn replay<R: RuleSet, B: Runtime<R>>(
    log: &[(u64, R::Command)],
    mut runtime: B,
    until: u64,
) -> B {
    // 途中のティックから再開するランタイムでは、それより前のコマンドは適用済みとして飛ばす。
    let mut next = log.partition_point(|(tick, _)| *tick < runtime.tick());
    loop {
        while let Some((tick, command)) = log.get(next) {
            if *tick > runtime.tick() {
                break;
            }
            runtime.command(command.clone());
            next += 1;
        }
        if runtime.tick() >= until {
            return runtime;
        }
        runtime.step();
    }
}
