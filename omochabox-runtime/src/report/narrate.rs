//! The display traits (`Narrate` / `NarrateAs`) and the default display, `DebugText`.

use omochabox::{RuleSet, Visibility};

/// The display of a rule set. It lives outside the rules, never in the rule modules.
///
/// Make a type in the crate that writes the display and implement this for it. (The rule set type `Rules` may be in
/// another crate, where it cannot be implemented directly.)
///
/// ```ignore
/// pub struct GameText;
/// impl Narrate for GameText {
///     type Rules = my_game::rules::Rules;
///     const STEP: &'static str = "turn";
///     fn event(event: &my_game::Event) -> String { ... }
///     fn state(state: &my_game::State) -> Vec<String> { ... }
/// }
/// ```
pub trait Narrate {
    /// The rule set to display
    type Rules: RuleSet;
    /// What a step is called ("turn", "t" and so on)
    const STEP: &'static str;
    /// Turns one event into text
    fn event(event: &EventOf<Self>) -> String;
    /// Turns the state into text (several lines)
    fn state(state: &StateOf<Self>) -> Vec<String>;

    /// Turns an event into text, together with the state right after it happened. By default this is
    /// [`Narrate::event`].
    ///
    /// Override it when the state has context the display needs, such as looking up a line of dialogue by the current
    /// stage number. That way events do not grow for the sake of the display. The state is the one **after** the command
    /// or step was applied.
    fn event_in(event: &EventOf<Self>, state: &StateOf<Self>) -> String {
        let _ = state;
        Self::event(event)
    }

    /// Whether the event is a minor one. The default is `false`: no event is minor.
    ///
    /// With `#!quiet` at the top of a script, events that return true are left out of the log (text, brief and jsonl).
    /// Return true for what happens every step and does not matter to the story (small enemies moving, experience
    /// points, time passing) to keep the expected logs of long scripts readable. A step with nothing left gets no
    /// heading either. As with [`Narrate::event_in`], the state is the one **after** the command or step was applied.
    /// Coverage (`Coverage`) and `Fuzz` still count these events.
    fn minor(event: &EventOf<Self>, state: &StateOf<Self>) -> bool {
        let _ = (event, state);
        false
    }
}

/// A function that creates a starting position from a name (`Starts::start`, held by `Coverage::starts`).
pub type StartFn<S> = fn(&str) -> Option<S>;

/// Named starting positions. Choose one with `#!from name` at the top of a script, or `--from name` of the CLI.
///
/// Implement it for the display type (the one that implements `Narrate`, on the side that may use the runtime) and
/// register it with `Entry::starts` / `Coverage::starts`. Build each position with a function of the game: one
/// advanced by a bot, one made from a series of staging commands and so on. The same name must always give the same
/// position, because expected logs depend on it.
///
/// ```ignore
/// impl Starts for ErrandText {
///     const STARTS: &'static [&'static str] = &["forest"];
///     fn start(name: &str) -> Option<Errand> {
///         match name {
///             "forest" => Some(in_forest()),
///             _ => None,
///         }
///     }
/// }
/// ```
pub trait Starts: Narrate {
    /// The names of the starting positions (shown by `--commands` and in errors)
    const STARTS: &'static [&'static str];
    /// Creates a starting position from a name. `None` for unknown names
    fn start(name: &str) -> Option<StateOf<Self>>;
}

/// The default display, usable before you write any wording. It prints events and states as `Debug` output.
///
/// Use it to get something running first. When you want wording, implement `Narrate` for your own type and replace it.
///
/// ```ignore
/// cli::main(&[cli::Entry::new::<DebugText<my_game::rules::Rules>>("my_game")])
/// ```
pub struct DebugText<R>(std::marker::PhantomData<fn() -> R>);

impl<R: RuleSet> Narrate for DebugText<R>
where
    R::State: std::fmt::Debug,
    R::Event: std::fmt::Debug,
{
    type Rules = R;
    const STEP: &'static str = "step";

    fn event(event: &R::Event) -> String {
        format!("{event:?}")
    }

    fn state(state: &R::State) -> Vec<String> {
        vec![format!("{state:?}")]
    }
}

/// The event type of the rule set that the display `N` handles.
pub type EventOf<N> = <<N as Narrate>::Rules as RuleSet>::Event;
/// The state type of the rule set that the display `N` handles.
pub type StateOf<N> = <<N as Narrate>::Rules as RuleSet>::State;
/// The command type of the rule set of the display `N`
pub type CommandOf<N> = <<N as Narrate>::Rules as RuleSet>::Command;
/// The role type of the rule set of the display `N` (`Visibility`)
pub type RoleOf<N> = <<N as Narrate>::Rules as Visibility>::Role;

/// The display of the state per role (`show` in a script as a role sees it). Implement it for the display type when
/// the rule set implements [`Visibility`] and `--as` of the CLI should choose a role (`Entry::with_roles`).
///
/// There is no default implementation, because falling back to [`Narrate::state`] would put values the role cannot see
/// into `show`. The referee's `show` still uses [`Narrate::state`].
pub trait NarrateAs: Narrate
where
    Self::Rules: Visibility,
{
    /// Turns the state as `role` sees it into text (several lines).
    fn state_as(state: &StateOf<Self>, role: &RoleOf<Self>) -> Vec<String>;
}
