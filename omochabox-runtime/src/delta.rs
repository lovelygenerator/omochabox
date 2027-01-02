//! A runtime that follows the state through differences.
//!
//! - [`Tracked`]: wraps another runtime and collects how the state changed (a difference) on every command and step
//! - [`Replica`]: a copy that rebuilds the state from differences alone. It has no rules and is not a `Runtime`
//!
//! Use it to pass on only what changed instead of sending or projecting a large state every time (differential
//! updates over a network, updating the copy in an ECS or a renderer). Rules still take the state by value and return
//! it by value, so a plain `ValueRuntime` is not affected.
//!
//! Implement [`omochabox::Diff`] for the state type. How to compute a difference, and at what granularity to
//! compare, is up to each state.

use crate::runtime::Runtime;
use omochabox::{Diff, RuleSet};
use std::marker::PhantomData;

/// A runtime that wraps another one and collects the changes of the state as differences.
///
/// It holds one copy of the previous state, which is only created once and then updated with `Diff::apply`
/// (the state is not copied every time).
pub struct Tracked<R: RuleSet, B>
where
    R::State: Diff + Clone,
{
    inner: B,
    shadow: R::State,
    deltas: Vec<<R::State as Diff>::Delta>,
    _rules: PhantomData<R>,
}

impl<R: RuleSet, B: Runtime<R>> Tracked<R, B>
where
    R::State: Diff + Clone,
{
    /// Wraps `inner`. Only changes from the current state are collected.
    pub fn new(inner: B) -> Self {
        let shadow = inner.state().clone();
        Self {
            inner,
            shadow,
            deltas: Vec::new(),
            _rules: PhantomData,
        }
    }

    /// Takes out the collected differences, oldest first, leaving none.
    pub fn drain_deltas(&mut self) -> Vec<<R::State as Diff>::Delta> {
        std::mem::take(&mut self.deltas)
    }

    fn track(&mut self) {
        if let Some(delta) = Diff::diff(&self.shadow, self.inner.state()) {
            self.shadow.apply(&delta);
            self.deltas.push(delta);
        }
    }
}

impl<R: RuleSet, B: Runtime<R>> Runtime<R> for Tracked<R, B>
where
    R::State: Diff + Clone,
{
    fn command(&mut self, command: R::Command) -> Vec<R::Event> {
        let events = self.inner.command(command);
        self.track();
        events
    }

    fn step(&mut self) -> Vec<R::Event> {
        let events = self.inner.step();
        self.track();
        events
    }

    fn tick(&self) -> u64 {
        self.inner.tick()
    }

    fn state(&self) -> &R::State {
        self.inner.state()
    }
}

/// A copy that rebuilds the state from differences alone, for a client or a renderer. It does not run rules.
#[derive(Clone, Debug)]
pub struct Replica<S> {
    state: S,
    tick: u64,
}

impl<S: Diff> Replica<S> {
    /// Creates a copy from a state and its tick (from a snapshot, when joining late).
    pub fn new(state: S, tick: u64) -> Self {
        Self { state, tick }
    }

    /// Applies a difference.
    pub fn apply(&mut self, delta: &S::Delta) {
        self.state.apply(delta);
    }

    /// Applies several differences and sets the tick to `tick` (when an update for one step arrives).
    pub fn apply_frame(&mut self, tick: u64, deltas: &[S::Delta]) {
        for delta in deltas {
            self.state.apply(delta);
        }
        self.tick = tick;
    }

    /// The current state (read-only).
    pub fn state(&self) -> &S {
        &self.state
    }

    /// The tick that has been applied.
    pub fn tick(&self) -> u64 {
        self.tick
    }
}
