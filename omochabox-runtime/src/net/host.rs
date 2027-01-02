//! Networking where the side that owns the state (the host) sends each role only its view ([`Host`] / [`Client`]).
//!
//! In lockstep ([`Lockstep`](super::Lockstep)) everyone has the full state, so information cannot be hidden from an
//! opponent's program. Here only the host has the real state, and sends participants only **the state as their role
//! sees it** ([`Observe::view`]) and **the events that role saw** ([`omochabox::Visibility::event_as`]).
//!
//! # Procedure
//! 1. The host lets a participant in with a role (`join`). The participant claims the same role in [`Client::new`]
//! 2. The participant sends commands as the lines of [`Client::command_line`], and the host takes them with
//!    [`Host::receive`]. The host refuses unreadable lines, unknown participants, and commands that the role may not
//!    issue ([`Observe::may_issue`])
//! 3. The host applies the commands in the order received ([`Host::apply`]), and in a tick-based game advances one step
//!    ([`Host::step`])
//! 4. [`Host::flush`] makes an [`Update`] for each participant (the tick, the view and the events seen), which the
//!    participant takes with [`Client::apply`]. If the view and the events implement `Wire`, an `Update` is also one
//!    line of text
//!
//! The connection is not handled here (anything that carries lines one to one will do). Neither is authentication,
//! that is, whether participants really have the role they claim.

use omochabox::__tr as tr;
use std::collections::BTreeMap;
use std::fmt;

use omochabox::wire::{Reader, Wire, WireError, Writer};
use omochabox::{Observe, ParseCommandError, RuleSet};

use crate::runtime::{Runtime, ValueRuntime};

/// The number the host gives a participant (1, 2, … in the order they joined).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ClientId(pub u32);

/// What the host sends a participant: the tick, the state as the role sees it, and the events it saw since the last
/// one.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub struct Update<V, E> {
    /// The tick when it was sent (the number of steps taken)
    pub tick: u64,
    /// The state as the role sees it
    pub view: V,
    /// The events after the last update that the role could see (oldest first; redacted values stay redacted)
    pub events: Vec<E>,
}

impl<V, E> Update<V, E> {
    /// Creates one from a tick, a view and events (for the receiving side to put it together).
    pub fn new(tick: u64, view: V, events: Vec<E>) -> Self {
        Self { tick, view, events }
    }
}

impl<V: Wire, E: Wire> Wire for Update<V, E> {
    fn encode(&self, w: &mut Writer) {
        self.tick.encode(w);
        self.view.encode(w);
        self.events.encode(w);
    }

    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Update {
            tick: u64::decode(r)?,
            view: V::decode(r)?,
            events: Vec::<E>::decode(r)?,
        })
    }
}

/// A participant and what to send it (the return value of [`Host::flush`]).
pub type Outgoing<R> = (
    ClientId,
    Update<<R as Observe>::View, <R as RuleSet>::Event>,
);

/// Why the host did not accept a line.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum HostError {
    /// The participant never joined
    UnknownClient(ClientId),
    /// The line cannot be read as a command
    BadLine(ParseCommandError),
    /// The role may not issue this command (`Observe::may_issue` is false)
    NotAllowed {
        /// The role (name) of the participant
        role: String,
        /// The command as one line
        command: String,
    },
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HostError::UnknownClient(id) => write!(
                f,
                "{}",
                tr!(
                    "participant {} has not joined",
                    "参加者 {} は迎えていません",
                    id.0
                )
            ),
            HostError::BadLine(e) => write!(
                f,
                "{}",
                tr!(
                    "cannot read the line as a command: {e}",
                    "コマンドとして読めません: {e}"
                )
            ),
            HostError::NotAllowed { role, command } => {
                write!(
                    f,
                    "{}",
                    tr!(
                        "the role {role} may not issue `{command}`",
                        "役割 {role} はコマンド「{command}」を出せません"
                    )
                )
            }
        }
    }
}

impl std::error::Error for HostError {}

struct Guest<R: Observe> {
    role: R::Role,
    /// The events seen since the last update
    seen: Vec<R::Event>,
    /// The last view sent (if it has not changed, nothing is sent unless there are events)
    sent: Option<R::View>,
}

/// A host that owns the real state and sends each participant only its view.
pub struct Host<R: Observe> {
    runtime: ValueRuntime<R>,
    guests: BTreeMap<ClientId, Guest<R>>,
    next: u32,
    /// Commands, in the order received
    pending: Vec<R::Command>,
}

impl<R: Observe> Host<R>
where
    R::Event: Clone,
{
    /// Starts from the real state.
    pub fn new(state: R::State) -> Self {
        Self {
            runtime: ValueRuntime::from_state(state),
            guests: BTreeMap::new(),
            next: 1,
            pending: Vec::new(),
        }
    }

    /// Lets in a participant with `role` and returns its number. The next [`flush`](Self::flush) sends the current view.
    pub fn join(&mut self, role: R::Role) -> ClientId {
        let id = ClientId(self.next);
        self.next += 1;
        self.guests.insert(
            id,
            Guest {
                role,
                seen: Vec::new(),
                sent: None,
            },
        );
        id
    }

    /// Lets a participant go.
    pub fn leave(&mut self, client: ClientId) {
        self.guests.remove(&client);
    }

    /// The role of a participant
    pub fn role(&self, client: ClientId) -> Option<&R::Role> {
        self.guests.get(&client).map(|g| &g.role)
    }

    /// Receives a line from a participant (in the format of `format_command`) and queues it to be applied.
    ///
    /// # Errors
    ///
    /// If the participant never joined (`UnknownClient`), the line cannot be read (`BadLine`), or the role may not issue
    /// the command (`NotAllowed`). None of these change the state.
    pub fn receive(&mut self, client: ClientId, line: &str) -> Result<(), HostError> {
        let guest = self
            .guests
            .get(&client)
            .ok_or(HostError::UnknownClient(client))?;
        let command = R::parse_line(line).map_err(HostError::BadLine)?;
        if !R::may_issue(&command, &guest.role) {
            return Err(HostError::NotAllowed {
                role: guest.role.to_string(),
                command: R::format_command(&command),
            });
        }
        self.pending.push(command);
        Ok(())
    }

    /// The host itself issues a command (starting, staging and others that no role may issue). It is queued without checks.
    pub fn command(&mut self, command: R::Command) {
        self.pending.push(command);
    }

    /// Applies the queued commands in the order received (turn-based; no step is taken).
    /// Events from staging commands (`#[rule(command, staging)]`) are not shown to participants, only to the referee.
    pub fn apply(&mut self) {
        for command in std::mem::take(&mut self.pending) {
            let staged = R::is_staging(&command);
            let events = self.runtime.command(command);
            if !staged {
                self.share(&events);
            }
        }
    }

    /// Applies the queued commands, then advances one step (tick-based).
    pub fn step(&mut self) {
        self.apply();
        let events = self.runtime.step();
        self.share(&events);
    }

    fn share(&mut self, events: &[R::Event]) {
        for guest in self.guests.values_mut() {
            guest.seen.extend(
                events
                    .iter()
                    .filter_map(|e| R::event_as(e, Some(&guest.role))),
            );
        }
    }

    /// Makes what to send to each participant. Participants whose view has not changed and who saw no events since the last
    /// update get nothing.
    pub fn flush(&mut self) -> Vec<Outgoing<R>> {
        let tick = self.runtime.tick();
        let state = self.runtime.state();
        let mut out = Vec::new();
        for (id, guest) in &mut self.guests {
            let view = R::view(state, Some(&guest.role));
            if guest.seen.is_empty() && guest.sent.as_ref() == Some(&view) {
                continue;
            }
            guest.sent = Some(view.clone());
            out.push((
                *id,
                Update::new(tick, view, std::mem::take(&mut guest.seen)),
            ));
        }
        out
    }

    /// The real runtime (the referee's view; it is never sent to participants)
    pub fn runtime(&self) -> &ValueRuntime<R> {
        &self.runtime
    }
}

/// The participant's side, which receives views from the host. It does not have the full state.
pub struct Client<R: Observe> {
    role: R::Role,
    tick: u64,
    view: Option<R::View>,
    events: Vec<R::Event>,
}

impl<R: Observe> Client<R> {
    /// A participant with `role` (the same role as in the host's `join`).
    pub fn new(role: R::Role) -> Self {
        Self {
            role,
            tick: 0,
            view: None,
            events: Vec::new(),
        }
    }

    /// This participant's role
    pub fn role(&self) -> &R::Role {
        &self.role
    }

    /// The line to send for a command (`format_command`)
    pub fn command_line(&self, command: &R::Command) -> String {
        R::format_command(command)
    }

    /// Receives an update from the host.
    pub fn apply(&mut self, update: Update<R::View, R::Event>) {
        self.tick = update.tick;
        self.view = Some(update.view);
        self.events.extend(update.events);
    }

    /// The tick last received
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// The view last received (`None` if nothing has been received yet)
    pub fn view(&self) -> Option<&R::View> {
        self.view.as_ref()
    }

    /// Takes out the received events, leaving none (for a screen or a bot)
    pub fn take_events(&mut self) -> Vec<R::Event> {
        std::mem::take(&mut self.events)
    }
}

impl<R: RuleSet + Observe> fmt::Debug for Client<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("role", &self.role.to_string())
            .field("tick", &self.tick)
            .field("view", &self.view)
            .finish_non_exhaustive()
    }
}
