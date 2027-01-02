//! Types shared by rule declarations, used by the code that `#[rules]` generates.
//!
//! The contents are split into files by role, but the public paths stay `omochabox::rule::…`
//! (generated code refers to `::omochabox::rule::…`).

use std::fmt;

mod parse;
mod status;
mod visibility;

pub use parse::{
    parse_arg, quote_arg, split_line, ParseCommandError, ParseKeyError, SplitLineError,
};
pub(crate) use parse::{push_quoted, Words};
pub use status::{AttrValue, Status};
pub use visibility::{Observe, Scope, Seen, Visibility};

/// The result of a rule: the new state and the events that happened. Every aggregate uses this same shape.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Outcome<S, E> {
    /// The new state after the rule
    pub state: S,
    /// The events, in the order they happened. Empty if nothing happened
    pub events: Vec<E>,
}

impl<S, E> Outcome<S, E> {
    /// Returns only the state: nothing happened
    pub fn unchanged(state: S) -> Self {
        Self {
            state,
            events: Vec::new(),
        }
    }

    /// Returns a result with one event
    pub fn only_event(state: S, event: E) -> Self {
        Self {
            state,
            events: vec![event],
        }
    }

    /// Appends the events to `events` and returns the new state.
    ///
    /// Use it in tests to collect events while passing the state along:
    /// `s = Rules::step(s).collect_into(&mut events);`
    pub fn collect_into(self, events: &mut Vec<E>) -> S {
        events.extend(self.events);
        self.state
    }

    /// Applies another rule after this one (sequential composition). Its events go after the events of this result.
    ///
    /// Use it to chain functions of the form `S -> Outcome<S, E>`.
    ///
    /// ```
    /// use omochabox::Outcome;
    ///
    /// fn add(n: u32) -> Outcome<u32, &'static str> {
    ///     Outcome::only_event(n + 1, "added")
    /// }
    /// fn double(n: u32) -> Outcome<u32, &'static str> {
    ///     Outcome::only_event(n * 2, "doubled")
    /// }
    ///
    /// let out = add(1).then(double);
    /// assert_eq!(out.state, 4);
    /// assert_eq!(out.events, ["added", "doubled"]);
    /// ```
    pub fn then(self, rule: impl FnOnce(S) -> Outcome<S, E>) -> Outcome<S, E> {
        let mut events = self.events;
        let next = rule(self.state);
        events.extend(next.events);
        Outcome {
            state: next.state,
            events,
        }
    }

    /// Maps the state and leaves the events as they are.
    ///
    /// Use it to put the result of a part (a field of the aggregate, a nested rule set) back into the whole state.
    /// This is lifting, and it goes together with [`map_events`](Self::map_events).
    pub fn map_state<T>(self, f: impl FnOnce(S) -> T) -> Outcome<T, E> {
        Outcome {
            state: f(self.state),
            events: self.events,
        }
    }

    /// Maps each event and leaves the state as it is.
    ///
    /// Use it to wrap the events of a part's rules in the event type of the whole (`.map_events(Event::Battle)`).
    ///
    /// ```
    /// use omochabox::Outcome;
    ///
    /// #[derive(Debug, PartialEq)]
    /// enum Event {
    ///     Inner(&'static str),
    /// }
    /// struct Whole {
    ///     part: u32,
    /// }
    ///
    /// let part = Outcome::only_event(3_u32, "moved");
    /// let whole = part
    ///     .map_events(Event::Inner)
    ///     .map_state(|part| Whole { part });
    /// assert_eq!(whole.state.part, 3);
    /// assert_eq!(whole.events, [Event::Inner("moved")]);
    /// ```
    pub fn map_events<E2>(self, f: impl FnMut(E) -> E2) -> Outcome<S, E2> {
        Outcome {
            state: self.state,
            events: self.events.into_iter().map(f).collect(),
        }
    }
}

/// The result of a rule with a diagnostic value: the `Outcome`, plus `diag`, a value counted within one command.
///
/// It carries values that invariants or measurements want to check but that belong in neither the state nor the
/// events, such as the length of a chain or the number of triggers processed. Only commands that return a
/// diagnostic value use an alias of this type as their return type
/// (`pub type Traced = omochabox::Traced<State, Event, Diag>;`). Other rules keep returning `Outcome`.
///
/// Only [`RuleSet::handle_traced`] returns the diagnostic value; `handle`, which scripts, runtimes and rendering
/// call, drops it. The testing helpers receive it (`Fuzz::check_diag`, `FuzzRun::diags`, `Driver::last_diag`).
///
/// ```
/// use omochabox::{Outcome, Traced};
///
/// let traced: Traced<u32, &str, u8> = Traced::new(Outcome::only_event(3, "chained"), 2);
/// assert_eq!(traced.diag, 2);
/// assert_eq!(traced.outcome.state, 3);
/// ```
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Traced<S, E, D> {
    /// The result of the rule (state and events)
    pub outcome: Outcome<S, E>,
    /// The diagnostic value (it does not appear in the state, the events or the logs)
    pub diag: D,
}

impl<S, E, D> Traced<S, E, D> {
    /// Pairs a result with a diagnostic value.
    pub fn new(outcome: Outcome<S, E>, diag: D) -> Self {
        Self { outcome, diag }
    }
}

impl<S, E, D: Default> From<Outcome<S, E>> for Traced<S, E, D> {
    /// A result without a diagnostic value (`Default` is used).
    fn from(outcome: Outcome<S, E>) -> Self {
        Self::new(outcome, D::default())
    }
}

/// A helper that extracts the state, event and diagnostic types from the return type `Traced` (or an alias of it).
/// It is for the code generated by `#[rules]`, not for direct use.
#[doc(hidden)]
pub trait TracedParts {
    /// The state type
    type State;
    /// The event type
    type Event;
    /// The diagnostic value type
    type Diag;
}

impl<S, E, D> TracedParts for Traced<S, E, D> {
    type State = S;
    type Event = E;
    type Diag = D;
}

/// A rule set generated by `#[rules]`. Everything around the rules (runners, the CLI, tests) works through this
/// trait, so it does not have to be rewritten for each aggregate.
pub trait RuleSet {
    /// The state type of the aggregate
    type State: 'static;
    /// The type of the events (domain events) that rules return
    type Event: 'static;
    /// An action from outside (`#[rules]` generates it as an enum)
    type Command: Clone + fmt::Debug;
    /// The type of the diagnostic value of commands: that of the commands returning `Traced`, or `()` if there are
    /// none (`#[rules]` generates it; write `type Diag = ();` when implementing this by hand)
    type Diag: Default + Clone + fmt::Debug + 'static;
    /// The list of commands (names and parameter names).
    const COMMANDS: &'static [CommandSpec];
    /// The rules applied every step (every turn or every tick), in ascending `order`.
    const ON_STEP: &'static [RuleOf<Self::State, Self::Event>];
    /// Applies a command to the state by dispatching it to its rule function
    fn handle(state: Self::State, command: Self::Command) -> Outcome<Self::State, Self::Event>;
    /// Applies a command to the state and returns the result with its diagnostic value: the command's own value if it
    /// returns `Traced`, otherwise `Diag::default()`. The testing helpers (`Fuzz`, `Driver`) call this. The default
    /// implementation adds the default diagnostic value to `handle`.
    fn handle_traced(
        state: Self::State,
        command: Self::Command,
    ) -> Traced<Self::State, Self::Event, Self::Diag> {
        Traced::from(Self::handle(state, command))
    }
    /// The name of a command (the rule function name).
    fn command_name(command: &Self::Command) -> &'static str;
    /// Creates a command from a name and argument strings (for scripts and the CLI)
    ///
    /// # Errors
    ///
    /// `UnknownCommand` if there is no command with that name, `WrongArgCount` if the number of arguments does not
    /// match, and `BadArg` if an argument cannot be read.
    fn parse_command(name: &str, args: &[&str]) -> Result<Self::Command, ParseCommandError>;
    /// Writes a command as one line, `<name> <arg>...`. This is the inverse of `parse_command`: splitting the line
    /// with `split_line` and parsing it gives the command back. Arguments with spaces and the like are quoted by
    /// `quote_arg`.
    fn format_command(command: &Self::Command) -> String;

    /// Whether `#[rule(status)]` is declared. Without it, `advance` and `step until finished` in a script are errors
    /// when the script is read.
    const HAS_STATUS: bool = false;

    /// Whether `#[rule(clock)]` is declared. Without it, `step until clock T max N` in a script is an error when the
    /// script is read.
    const HAS_CLOCK: bool = false;

    /// The progress of the game (waiting for input, finished). It calls the function declared as
    /// `#[rule(status)] fn(&State) -> Status` in the `#[rules]` module, and is always `Running` if there is none.
    /// Keep it a pure function.
    ///
    /// It is used by `advance` in scripts, to stop after the end of the game, by `Fuzz::stop_on_finished`, and to count
    /// the steps until the end.
    fn status(state: &Self::State) -> Status {
        let _ = state;
        Status::Running
    }

    /// The in-game time, such as the turn number. Declare it with `#[rule(clock)] fn(&State) -> Option<u64>`. The
    /// default is `None`, which means the outer step count is used.
    ///
    /// In a game where a command advances time (action-driven, without `on_step`), the outer step count stays at 0.
    /// Returning the in-game time here puts it in the headings of script logs (`[turn 12]`), and adds it to jsonl as
    /// `clock`. `@T` in a script still counts outer steps. Keep it a pure function.
    fn clock(state: &Self::State) -> Option<u64> {
        let _ = state;
        None
    }

    /// Advances one step: applies the rules of `ON_STEP` in `order` and joins their events. Runtimes, testing helpers
    /// and state diagrams call this. Do not loop over `ON_STEP` by hand.
    fn step(state: Self::State) -> Outcome<Self::State, Self::Event> {
        let mut state = state;
        let mut events = Vec::new();
        for rule in Self::ON_STEP {
            let out = (rule.apply)(state);
            state = out.state;
            events.extend(out.events);
        }
        Outcome { state, events }
    }

    /// Whether this is a staging command (`#[rule(command, staging)]`).
    fn is_staging(command: &Self::Command) -> bool {
        let name = Self::command_name(command);
        Self::COMMANDS
            .iter()
            .any(|spec| spec.staging && spec.name == name)
    }

    /// Reads a command from one line of `format_command` (`<name> <arg>...`, with quotes). The inverse of
    /// `format_command`.
    ///
    /// # Errors
    ///
    /// `BadLine` if the line cannot be split into words, and `EmptyLine` if it is empty or only a comment.
    /// Otherwise the same as [`RuleSet::parse_command`].
    fn parse_line(line: &str) -> Result<Self::Command, ParseCommandError> {
        let words = split_line(line).map_err(ParseCommandError::BadLine)?;
        let (name, args) = words.split_first().ok_or(ParseCommandError::EmptyLine)?;
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        Self::parse_command(name, &args)
    }
}
/// An optional trait that replaces the random generator in the state. Implement it for the rule set type `Rules`.
///
/// Rules keep the generator in the state for determinism, so a bot that copies the state and tries moves on the
/// copy can see what the generator will produce next: where enemies will shoot, which card comes next. A person
/// cannot see that future, so the results of such a bot do not stand in for a person's. With `reseed`, the
/// lookahead helper (`omochabox_runtime::testing::Lookahead::reseeded`) replaces the generator with one seeded by
/// the bot before trying a move, so the future becomes a different one drawn from the same distribution.
///
/// - Replace only the generators whose output **the bot cannot know**. If the game splits its randomness into
///   streams (progress, generation and so on), the knowable ones (cosmetic effects, generation that is already
///   revealed) can stay
/// - A hidden future that was **already made** from the generator (the order of a shuffled deck, queued pieces) is
///   not hidden by replacing the generator. Remake it inside `reseed` with the new generator (shuffle the deck
///   again). Do not remake what the bot can see (revealed cards, the board)
/// - To make several streams from one seed, seed each of them with a value drawn from `Rng::new(seed)`
/// - Keep it a pure function of the state and the seed. Running rules (scripts, `Fuzz`, runtimes) does not use this
///   trait, so implementing it does not change expected script logs
///
/// ```ignore
/// impl omochabox::Reseed for rules::Rules {
///     fn reseed(state: &mut State, seed: u64) {
///         state.rng = omochabox::Rng::new(seed);
///     }
/// }
/// ```
pub trait Reseed: RuleSet {
    /// Replaces the generators in the state with ones made from `seed`.
    fn reseed(state: &mut Self::State, seed: u64);
}

/// A step rule of an aggregate with state `S` and event `E`.
pub type RuleOf<S, E> = StepRule<S, Outcome<S, E>>;

/// A helper that extracts the state and event types from the return type `Outcome` (or an alias of it).
/// It is for the code generated by `#[rules]`, not for direct use.
#[doc(hidden)]
pub trait OutcomeParts {
    /// The state type
    type State;
    /// The event type
    type Event;
}

impl<S, E> OutcomeParts for Outcome<S, E> {
    type State = S;
    type Event = E;
}

/// A rule applied every step (`#[rule(on_step, order = N)]`), in ascending `order`.
pub struct StepRule<S, O> {
    /// The name of the rule function
    pub name: &'static str,
    /// The position in the application order (ascending)
    pub order: u32,
    /// The function that takes the state and returns the result
    pub apply: fn(S) -> O,
}

/// The name and parameter names of a command (for the CLI, documentation and tests).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CommandSpec {
    /// The command name (the rule function name)
    pub name: &'static str,
    /// The parameter names, in declaration order
    pub params: &'static [&'static str],
    /// The parameter types as written in the source, in declaration order and as many as `params`
    /// (for example `UnitId` or `Option<u32>`)
    pub types: &'static [&'static str],
    /// Whether this is a staging command (`#[rule(command, staging)]`), which only builds positions for scripts and
    /// tests and is not used in normal play. `Fuzz` leaves it out of its missing-command check and of coverage, and
    /// `--commands` of the CLI lists it separately.
    pub staging: bool,
}

/// An enum used as a script argument (implemented by `#[derive(omochabox::Arg)]`). It reads and writes by name and
/// lists all its values.
///
/// Reading and writing by name go through `FromStr` / `Display`, which the derive also implements. Use `ALL` to go
/// through every value in bots and tests.
pub trait Arg: Sized + 'static {
    /// All the values, in declaration order
    const ALL: &'static [Self];
    /// The name used in scripts
    fn arg_name(&self) -> &'static str;
}
