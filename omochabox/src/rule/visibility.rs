//! What each role can see ([`Visibility`], [`Scope`], [`Seen`]).

use std::fmt;
use std::str::FromStr;

use super::RuleSet;

/// An optional trait that tells the outside who can see what (roles). Implement it for the rule set type `Rules`.
///
/// Hidden information (hands, stolen cards, secret seeds) is **part of the rules of the game**, so it belongs with
/// the rules and not with the display. Script logs and `--as` of the CLI hide events and commands from each role
/// according to [`Scope`]. The referee (a viewer without a role) always sees everything.
///
/// - Roles are read and written by name (`Display` / `FromStr`, the same form as in scripts, `--as p3` of the CLI and
///   `Status::awaiting_from`)
/// - By default, staging commands are visible only to the referee and other commands to everyone
/// - This only hides information in logs and displays. In lockstep networking (`net::Lockstep`) every peer has the
///   full state, so nothing is hidden from an opponent's program. To really hide it, implement [`Observe`] and let
///   the side that owns the state (`net::Host`) send each role only its view
///
/// ```ignore
/// impl omochabox::Visibility for rules::Rules {
///     type Role = Role;   // spectator / p1 / p2 …
///     fn roles(state: &Game) -> Vec<Role> { ... }
///     fn event_scope(event: &Event) -> Scope<Role, Event> {
///         match event {
///             Event::Stole { thief, victim, card } => Scope::Redacted {
///                 full: vec![Role::Seat(*thief), Role::Seat(*victim)],
///                 others: Event::Stole { thief: *thief, victim: *victim, card: None },
///             },
///             Event::Ignored { seat, .. } => Scope::Only(vec![Role::Seat(*seat)]),
///             _ => Scope::All,
///         }
///     }
/// }
/// ```
pub trait Visibility: RuleSet {
    /// The role of a viewer, without the referee (a spectator, each seat and so on)
    type Role: Clone + PartialEq + fmt::Display + FromStr + 'static;

    /// The roles possible in this state, including spectators. Tests use it to check the view of every role.
    fn roles(state: &Self::State) -> Vec<Self::Role>;

    /// Who sees an event.
    fn event_scope(event: &Self::Event) -> Scope<Self::Role, Self::Event>;

    /// Who sees a command (an action line in scripts and logs). By default, staging commands (`staging`) are visible
    /// only to the referee and other commands to everyone.
    fn command_scope(command: &Self::Command) -> Scope<Self::Role, Self::Command> {
        if Self::is_staging(command) {
            Scope::Only(Vec::new())
        } else {
            Scope::All
        }
    }

    /// The event as `role` sees it (`None` is the referee): `None` if it is hidden, or the redacted value if that is
    /// what the role sees.
    fn event_as(event: &Self::Event, role: Option<&Self::Role>) -> Option<Self::Event>
    where
        Self::Event: Clone,
    {
        match Self::event_scope(event).seen_by(role) {
            Seen::Hidden => None,
            Seen::Same => Some(event.clone()),
            Seen::Other(other) => Some(other),
        }
    }
}

/// An optional trait that gives the outside the state as a role sees it (an observation). Implement it for the rule
/// set type in addition to [`Visibility`].
///
/// Bots (`testing::RolePolicy`) and networking (`net::Host` / `net::Client`) receive, for each role, only the value
/// of [`view`](Self::view) and the events that role can see ([`Visibility::event_as`]). They never get the full
/// state, so they cannot use hands, deck orders or random futures that a person could not see.
///
/// ```ignore
/// impl omochabox::Observe for rules::Rules {
///     type View = View;                       // your game's type for the state as a role sees it
///     fn view(state: &Game, role: Option<&Role>) -> View {
///         view::view(state, role.copied())    // reuse the game's own view(state, Option<Role>) function
///     }
///     fn may_issue(command: &Command, role: &Role) -> bool {
///         command.seat().map_or(false, |seat| *role == Role::Seat(seat)) // only commands of its own seat
///     }
/// }
/// ```
pub trait Observe: Visibility {
    /// The state as a role sees it. `Debug` is used for display and in test failure messages
    type View: Clone + PartialEq + fmt::Debug + 'static;

    /// The state as `role` sees it (`None` is the referee). The referee's view may contain everything.
    fn view(state: &Self::State, role: Option<&Self::Role>) -> Self::View;

    /// Whether `role` may issue this command. The side that owns the state (`net::Host`) checks it before applying a
    /// received command, so that nobody issues commands for another seat. By default nobody may issue staging
    /// commands, and everything else is allowed.
    fn may_issue(command: &Self::Command, role: &Self::Role) -> bool {
        let _ = role;
        !Self::is_staging(command)
    }
}

/// Who sees an event or a command ([`Visibility`]). The referee always sees the original value.
#[derive(Clone, PartialEq, Debug)]
pub enum Scope<R, T> {
    /// Everyone sees the original value
    All,
    /// Only the listed roles (and the referee) see the original value. Other roles see nothing
    Only(Vec<R>),
    /// The roles in `full` (and the referee) see the original value, and other roles see the redacted value `others`,
    /// such as "stole 1 card" without the card. The redacted value is exactly what those roles observed
    Redacted {
        /// The roles that see the original value
        full: Vec<R>,
        /// The value shown to the other roles
        others: T,
    },
}

/// A value as a role sees it (the result of [`Scope::seen_by`]).
#[derive(Clone, PartialEq, Debug)]
pub enum Seen<T> {
    /// It is hidden
    Hidden,
    /// The original value is visible
    Same,
    /// A redacted value is visible
    Other(T),
}

impl<R: PartialEq, T> Scope<R, T> {
    /// The value as `role` sees it (`None` is the referee).
    pub fn seen_by(self, role: Option<&R>) -> Seen<T> {
        let Some(role) = role else {
            return Seen::Same;
        };
        match self {
            Scope::All => Seen::Same,
            Scope::Only(roles) => {
                if roles.contains(role) {
                    Seen::Same
                } else {
                    Seen::Hidden
                }
            }
            Scope::Redacted { full, others } => {
                if full.contains(role) {
                    Seen::Same
                } else {
                    Seen::Other(others)
                }
            }
        }
    }
}
