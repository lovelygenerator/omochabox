//! Bots per role ([`RolePolicy`]), and [`Seats`], which seats them together as one bot.

use omochabox::__tr as tr;
use std::collections::VecDeque;

use omochabox::{Observe, RuleSet};
use omochabox_bot::{Bot, Sight};

use super::{Policy, Rng};

/// A bot per role: it chooses the next command from only the state as its role sees it ([`Observe::view`]) and the events
/// its role could see ([`omochabox::Visibility::event_as`]).
///
/// It never gets the full state, so it cannot use an opponent's hidden cards, the order of a deck or the random future, and
/// can stand in for how a person plays. `None` means "nothing now". Draw random numbers only from the given `Rng`, for
/// determinism. A function `FnMut(&mut Rng, &Role, &View) -> Option<Command>` works as a bot per role as is.
pub trait RolePolicy<R: Observe> {
    /// Chooses from `view`, the state as `role` sees it, and `seen`, the events seen since the last choice (oldest first).
    fn choose(
        &mut self,
        rng: &mut Rng,
        role: &R::Role,
        view: &R::View,
        seen: &[R::Event],
    ) -> Option<R::Command>;

    /// Called at the start of the run of each seed (like [`Policy::reset`]).
    fn reset(&mut self) {}
}

impl<R, F> RolePolicy<R> for F
where
    R: Observe,
    F: FnMut(&mut Rng, &R::Role, &R::View) -> Option<R::Command>,
{
    fn choose(
        &mut self,
        rng: &mut Rng,
        role: &R::Role,
        view: &R::View,
        _seen: &[R::Event],
    ) -> Option<R::Command> {
        self(rng, role, view)
    }
}

/// 対戦相手(`Bot`)を、役割ごとの遊び手として使う。
struct Seated<B>(B);

impl<R: Observe, B: Bot<R>> RolePolicy<R> for Seated<B> {
    fn choose(
        &mut self,
        rng: &mut Rng,
        role: &R::Role,
        view: &R::View,
        seen: &[R::Event],
    ) -> Option<R::Command> {
        let mut rng = omochabox::Rng::new(rng.next_u64());
        self.0.choose(&mut rng, &Sight::new(role, view, seen))
    }

    fn reset(&mut self) {
        self.0.reset();
    }
}

struct Seat<'a, R: Observe> {
    role: R::Role,
    policy: Box<dyn RolePolicy<R> + 'a>,
    /// The events seen since the last choice
    seen: VecDeque<R::Event>,
}

/// Seats bots per role together as one bot ([`Policy`]), to pass to `Fuzz::policy`.
///
/// - Who is asked: if the progress of the game (`#[rule(status)]`) is waiting for input and names roles, only those.
///   Otherwise (in progress, or waiting without names) everyone seated. They are asked in turn from a randomly chosen seat,
///   and the first command chosen is used. If everyone returns `None`, the game advances one step
/// - Each seat gets only the state as its role sees it and the events its role could see, never the referee's view
/// - [`Observe::may_issue`] checks that the command belongs to the seated role. Choosing one that the role may not issue is
///   a failure, so that mistakes in a bot are found early
///
/// ```ignore
/// let seats = Seats::<Rules>::new()
///     .seat(Role::Seat(Seat::P1), greedy)
///     .seat(Role::Seat(Seat::P2), |rng: &mut Rng, role: &Role, v: &View| random(rng, role, v));
/// Fuzz::<Rules>::new().policy(seats).stop_on_finished().run();
/// ```
pub struct Seats<'a, R: Observe> {
    seats: Vec<Seat<'a, R>>,
}

impl<R: Observe> Default for Seats<'_, R> {
    fn default() -> Self {
        Self { seats: Vec::new() }
    }
}

impl<'a, R: Observe> Seats<'a, R> {
    /// A table with nobody seated.
    pub fn new() -> Self {
        Self::default()
    }

    /// Seats a bot as `role` (seats are in the order they are added).
    pub fn seat(mut self, role: R::Role, policy: impl RolePolicy<R> + 'a) -> Self {
        self.seats.push(Seat {
            role,
            policy: Box::new(policy),
            seen: VecDeque::new(),
        });
        self
    }

    /// Seats a computer opponent ([`omochabox_bot::Bot`]) as `role`: the same one your screen asks. Its random numbers come
    /// from the `Rng` of the run, so the same seed gives the same game.
    ///
    /// ```ignore
    /// let seats = Seats::<Rules>::new().bot(Side::Black, ROSTER[0]).bot(Side::White, ROSTER[1]);
    /// ```
    pub fn bot(self, role: R::Role, bot: impl Bot<R> + 'a) -> Self {
        self.seat(role, Seated(bot))
    }

    /// The seated roles, in seat order
    pub fn roles(&self) -> Vec<R::Role> {
        self.seats.iter().map(|s| s.role.clone()).collect()
    }

    /// The numbers of the seats to ask, in seat order.
    fn asked(&self, state: &R::State) -> Vec<usize> {
        let all = || (0..self.seats.len()).collect();
        if !R::HAS_STATUS {
            return all();
        }
        let status = R::status(state);
        let names = status.awaiting_roles();
        if names.is_empty() {
            return all();
        }
        (0..self.seats.len())
            .filter(|&i| {
                let name = self.seats[i].role.to_string();
                names.contains(&name)
            })
            .collect()
    }
}

impl<R: Observe> Policy<R> for Seats<'_, R>
where
    R::Event: Clone,
{
    fn choose(&mut self, rng: &mut Rng, state: &R::State) -> Option<R::Command> {
        let asked = self.asked(state);
        if asked.is_empty() {
            return None;
        }
        let first = rng.below(asked.len() as u64) as usize;
        for k in 0..asked.len() {
            let seat = &mut self.seats[asked[(first + k) % asked.len()]];
            let view = R::view(state, Some(&seat.role));
            let seen: Vec<R::Event> = seat.seen.drain(..).collect();
            if let Some(command) = seat.policy.choose(rng, &seat.role, &view, &seen) {
                assert!(
                    R::may_issue(&command, &seat.role),
                    "{}",
                    tr!(
                        "the bot for role {} chose {}, which that role may not issue",
                        "役割 {} の遊び手が、出してはいけないコマンド {} を選んだ",
                        seat.role,
                        R::format_command(&command),
                    )
                );
                return Some(command);
            }
        }
        None
    }

    fn reset(&mut self) {
        for seat in &mut self.seats {
            seat.seen.clear();
            seat.policy.reset();
        }
    }

    fn observe(&mut self, _state: &R::State, events: &[R::Event]) {
        for seat in &mut self.seats {
            seat.seen.extend(
                events
                    .iter()
                    .filter_map(|e| R::event_as(e, Some(&seat.role))),
            );
        }
    }

    /// Events from staging are only for the referee (as with `--as` in logs and `net::Host`), so no seat gets them.
    fn observe_staged(&mut self, _state: &R::State, _events: &[R::Event]) {}
}

/// The events as `role` sees them (without the hidden ones, and with redacted values redacted).
/// Use it to get the events of a role in hand-written tests and screens.
pub fn seen_by<R: Observe>(events: &[R::Event], role: Option<&R::Role>) -> Vec<R::Event>
where
    R::Event: Clone,
{
    events.iter().filter_map(|e| R::event_as(e, role)).collect()
}

impl<R: RuleSet + Observe> Seats<'_, R> {
    /// The number of occupied seats
    pub fn len(&self) -> usize {
        self.seats.len()
    }

    /// `true` if nobody is seated
    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }
}
