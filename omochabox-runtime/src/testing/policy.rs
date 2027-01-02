//! Bots ([`Policy`]), with a fixed procedure ([`Fixed`]) and lookahead ([`Lookahead`]).

use omochabox::{Outcome, Reseed, RuleSet};

use super::Rng;

/// A bot: it looks at the state and chooses the next command.
///
/// `None` means "no command now, advance one step". Draw random numbers only from the given `Rng`, so that the same seed
/// gives the same sequence (determinism). A function that chooses at random, `FnMut(&mut Rng, &State) -> Command`, works as
/// a bot as is. Pass a bot to [`Fuzz::policy`](super::Fuzz::policy) to make the sequences of an invariant test.
pub trait Policy<R: RuleSet> {
    /// Looks at the state and chooses a command.
    fn choose(&mut self, rng: &mut Rng, state: &R::State) -> Option<R::Command>;

    /// Called at the start of the run of each seed (also before the same seed runs again to check determinism).
    /// A bot with state of its own returns to its initial state here. Without any, keep the default.
    fn reset(&mut self) {}

    /// Receives the events of each operation (a command or a step) and the state right after it (`Fuzz` calls it).
    /// A bot that chooses by the last events remembers them here. By default it does nothing.
    /// To receive only the events a role can see, use [`Seats`](super::Seats).
    fn observe(&mut self, state: &R::State, events: &[R::Event]) {
        let _ = (state, events);
    }

    /// Called instead of [`observe`](Policy::observe) after a staging command (`#[rule(command, staging)]`).
    /// Events from staging are only for the referee, so bots per role ([`Seats`](super::Seats)) do not get them.
    /// For a bot that sees the full state, the default (the same as `observe`) is fine.
    fn observe_staged(&mut self, state: &R::State, events: &[R::Event]) {
        self.observe(state, events);
    }
}

impl<R, F> Policy<R> for F
where
    R: RuleSet,
    F: FnMut(&mut Rng, &R::State) -> R::Command,
{
    fn choose(&mut self, rng: &mut Rng, state: &R::State) -> Option<R::Command> {
        Some(self(rng, state))
    }
}

/// A bot that gives commands in a fixed order, then only advances steps. It starts over for each seed.
pub struct Fixed<C> {
    commands: Vec<C>,
    next: usize,
}

impl<C> Fixed<C> {
    /// The commands to give, one per move from the first.
    pub fn new(commands: impl IntoIterator<Item = C>) -> Self {
        Self {
            commands: commands.into_iter().collect(),
            next: 0,
        }
    }
}

impl<R: RuleSet> Policy<R> for Fixed<R::Command> {
    fn choose(&mut self, _rng: &mut Rng, _state: &R::State) -> Option<R::Command> {
        let command = self.commands.get(self.next).cloned();
        self.next += 1;
        command
    }

    fn reset(&mut self) {
        self.next = 0;
    }
}

impl<C> Fixed<C> {
    /// Hands over to `policy` once the fixed commands have been given.
    ///
    /// When a starting command (such as `start veteran 1`) sets up the game before a bot plays, this lets you begin with
    /// `Fuzz::new()` (whose initial state is `Default`), so [`FuzzRun::scenario`](super::FuzzRun::scenario) is a script as is.
    /// (A position made by `from_start` cannot be written in a script.)
    ///
    /// ```ignore
    /// let runs = Fuzz::<Rules>::new()
    ///     .policy(Fixed::new([Command::Start { seed: 1 }]).then(Builder::new()))
    ///     .stop_on_finished()
    ///     .run();
    /// print!("{}", runs[0].scenario());
    /// ```
    pub fn then<P>(self, policy: P) -> Then<C, P> {
        Then {
            first: self,
            rest: policy,
        }
    }
}

/// A bot that hands over to another one after a fixed procedure ([`Fixed::then`]).
pub struct Then<C, P> {
    first: Fixed<C>,
    rest: P,
}

impl<R: RuleSet, P: Policy<R>> Policy<R> for Then<R::Command, P> {
    fn choose(&mut self, rng: &mut Rng, state: &R::State) -> Option<R::Command> {
        if self.first.next < self.first.commands.len() {
            <Fixed<R::Command> as Policy<R>>::choose(&mut self.first, rng, state)
        } else {
            self.rest.choose(rng, state)
        }
    }

    fn reset(&mut self) {
        <Fixed<R::Command> as Policy<R>>::reset(&mut self.first);
        self.rest.reset();
    }

    fn observe(&mut self, state: &R::State, events: &[R::Event]) {
        self.rest.observe(state, events);
    }

    fn observe_staged(&mut self, state: &R::State, events: &[R::Event]) {
        self.rest.observe_staged(state, events);
    }
}

/// Lookahead: a helper for bots that copies the state and tries commands and steps to see what comes next.
///
/// Rules are pure functions and the state is a value, so a bot can try as much as it likes on a copy of the current state.
/// But the state also holds the random generator, so a plain copy **shows the random future** as well: where an enemy will
/// shoot, what will be drawn next. The bot would choose by information a person cannot see, and its results would not stand
/// in for a person's.
///
/// - [`Lookahead::new`] copies the generator too (the future is visible). For games without randomness, or as a baseline
/// - [`Lookahead::reseeded`] replaces the generators in the copy with ones from `seed`, using [`Reseed`] of the rule set
///   (the real future stays hidden, and the bot tries another one drawn from the same distribution)
///
/// Draw `seed` from the `Rng` given to the bot, to keep determinism. **Compare the candidates for one move with the same
/// `seed`**; drawing a new one for each candidate would choose by luck instead of by merit. To even out the luck of the
/// future, draw several seeds, try each and combine the results.
///
/// ```ignore
/// fn choose(&mut self, rng: &mut Rng, state: &State) -> Option<Command> {
///     let seed = rng.next_u64(); // shared by the candidates for this move
///     candidates().into_iter().max_by_key(|&c| {
///         let mut look = Lookahead::<Rules>::reseeded(state, seed);
///         look.command(c.clone()).steps(24);
///         score(look.state())
///     })
/// }
/// ```
pub struct Lookahead<R: RuleSet> {
    state: Option<R::State>,
    events: Vec<R::Event>,
    steps: u64,
}

impl<R: RuleSet> Lookahead<R>
where
    R::State: Clone,
{
    /// Copies the state with its generator (the random future is visible).
    pub fn new(state: &R::State) -> Self {
        Self::from_state(state.clone())
    }

    /// Copies the state and replaces the generators with ones from `seed` (the random future is hidden).
    pub fn reseeded(state: &R::State, seed: u64) -> Self
    where
        R: Reseed,
    {
        let mut state = state.clone();
        R::reseed(&mut state, seed);
        Self::from_state(state)
    }
}

impl<R: RuleSet> Lookahead<R> {
    /// Takes the state as is, without copying it.
    pub fn from_state(state: R::State) -> Self {
        Self {
            state: Some(state),
            events: Vec::new(),
            steps: 0,
        }
    }

    fn apply(&mut self, f: impl FnOnce(R::State) -> Outcome<R::State, R::Event>) {
        let state = self.state.take().expect("the state is always present");
        let out = f(state);
        self.events.extend(out.events);
        self.state = Some(out.state);
    }

    /// Applies one command.
    pub fn command(&mut self, command: R::Command) -> &mut Self {
        self.apply(|s| R::handle(s, command));
        self
    }

    /// Advances one step (applies `ON_STEP` in order).
    pub fn step(&mut self) -> &mut Self {
        self.apply(R::step);
        self.steps += 1;
        self
    }

    /// Advances `n` steps.
    pub fn steps(&mut self, n: u64) -> &mut Self {
        for _ in 0..n {
            self.step();
        }
        self
    }

    /// Advances step by step until the condition is true or `max` steps have been taken. Returns `true` if it became true.
    /// The condition receives the state after each step and the events so far (since the lookahead started).
    pub fn step_until(
        &mut self,
        max: u64,
        mut done: impl FnMut(&R::State, &[R::Event]) -> bool,
    ) -> bool {
        for _ in 0..max {
            self.step();
            if done(self.state(), &self.events) {
                return true;
            }
        }
        false
    }

    /// The state now (after what was tried).
    #[allow(clippy::missing_panics_doc)] // 状態は常にある(操作の間だけ取り出す)
    pub fn state(&self) -> &R::State {
        self.state.as_ref().expect("the state is always present")
    }

    /// The events since the lookahead started, in order.
    pub fn events(&self) -> &[R::Event] {
        &self.events
    }

    /// The number of steps taken in the lookahead.
    pub fn steps_taken(&self) -> u64 {
        self.steps
    }

    /// Takes out the state after what was tried.
    #[allow(clippy::missing_panics_doc)] // 状態は常にある(操作の間だけ取り出す)
    pub fn into_state(mut self) -> R::State {
        self.state.take().expect("the state is always present")
    }
}
