//! The shape of an opponent ([`Bot`]) and what it can see ([`Sight`]).

use omochabox::{Observe, Rng};

/// What a bot can see when it is asked to choose: its role, the state as that role sees it, and the events that role saw.
///
/// There is no way from here to the full state, so a bot cannot use an opponent's hidden cards, the order of a deck or the
/// random future.
pub struct Sight<'a, R: Observe> {
    role: &'a R::Role,
    view: &'a R::View,
    seen: &'a [R::Event],
}

impl<'a, R: Observe> Sight<'a, R> {
    /// `view` is the state as `role` sees it ([`Observe::view`]), and `seen` the events that role saw since the last choice,
    /// oldest first ([`omochabox::Visibility::event_as`]). Pass `&[]` if the game's bots do not use events.
    pub fn new(role: &'a R::Role, view: &'a R::View, seen: &'a [R::Event]) -> Self {
        Self { role, view, seen }
    }

    /// The role the bot plays.
    pub fn role(&self) -> &'a R::Role {
        self.role
    }

    /// The state as the role sees it.
    pub fn view(&self) -> &'a R::View {
        self.view
    }

    /// The events the role saw since the last choice, oldest first.
    pub fn seen(&self) -> &'a [R::Event] {
        self.seen
    }
}

/// A computer opponent: it chooses a command from what its role can see.
///
/// Draw random numbers only from the given `rng`, so that the same seed gives the same game. To offer opponents that differ
/// in strength and style, implement this for [`Npc`](crate::Npc) with your game's style type.
pub trait Bot<R: Observe> {
    /// Chooses the next command. `None` means "nothing now".
    fn choose(&mut self, rng: &mut Rng, sight: &Sight<'_, R>) -> Option<R::Command>;

    /// Returns to the initial state before a new game. A bot that remembers nothing keeps the default.
    fn reset(&mut self) {}
}

/// Asks a bot for the next command of `role`. For screens, which hold the full state: only the view of `role` is passed on.
///
/// The bot gets no events. If it uses them, build the [`Sight`] yourself.
pub fn ask<R: Observe>(
    bot: &mut impl Bot<R>,
    rng: &mut Rng,
    state: &R::State,
    role: &R::Role,
) -> Option<R::Command> {
    let view = R::view(state, Some(role));
    bot.choose(rng, &Sight::new(role, &view, &[]))
}
