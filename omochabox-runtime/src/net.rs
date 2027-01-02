//! Minimal lockstep networking.
//!
//! If everyone applies the same commands in the same order, deterministic rules give everyone the same state. This
//! module holds the minimal procedure for that, independent of the connection (`Transport`).
//!
//! # Procedure (one tick)
//! 1. Each player issues commands for the current tick with `Lockstep::command` (they reach the player and everyone
//!    else)
//! 2. When done, each calls `Lockstep::end_turn`, which announces "my commands for this tick are these N"
//! 3. `Lockstep::poll` takes in what has arrived. **If everyone's `end_turn` and that many commands are there**,
//!    `Lockstep::try_advance` applies them in the defined order and advances one step
//! 4. Each player then sends the state hash to everyone. If the hashes differ, [`Lockstep::desync`] returns the first
//!    tick where they did
//!
//! To join late, an existing player sends [`Message::snapshot`], and the newcomer reads it with
//! [`Message::into_snapshot`] and starts from `ValueRuntime::from_snapshot`. Everyone must add the newcomer
//! (`add_player`) at the same tick; who may join and when is up to the game.
//!
//! # Connections
//! [`Transport`] only sends one line of text to everyone and takes one line that has arrived. You implement it for
//! sockets, WebSocket, Steam and so on. For tests and samples there is [`Loopback`], which connects players within one
//! process. A connection does not have to keep the order: delays and reordering are absorbed by the ticks and the
//! command counts. Loss (resending) and authentication are not handled.
//!
//! To hide information from an opponent's program, use [`Host`] / [`Client`], where only the host has the full state
//! and sends each role its view (for rule sets that implement `omochabox::Observe`).

use omochabox::{__pick as pick, __tr as tr};

mod host;

pub use host::{Client, ClientId, Host, HostError, Outgoing, Update};

use crate::runtime::Runtime;
use crate::sync::{state_hash, CommandQueue, PlayerCommand, PlayerId, RejectReason, Snapshot};
use omochabox::wire::{Reader, Wire, WireError, Writer};
use omochabox::RuleSet;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;

/// One message exchanged between players. It becomes one line of text (`Wire`).
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Message {
    /// A command, carried as the line of `format_command`
    Command {
        /// The tick it is for
        tick: u64,
        /// The player who sent it
        player: PlayerId,
        /// The sending order within the player
        seq: u32,
        /// The line of `RuleSet::format_command`
        line: String,
    },
    /// "My commands for this tick are these `count`"
    Done {
        /// The tick it is for
        tick: u64,
        /// The player who sent it
        player: PlayerId,
        /// The number of commands issued for that tick
        count: u32,
    },
    /// The state hash after advancing one step (at step `tick`)
    Hash {
        /// The tick after advancing
        tick: u64,
        /// The player who sent it
        player: PlayerId,
        /// The value of `state_hash`
        hash: u64,
    },
    /// A snapshot of the state for joining late (the line of `Snapshot::to_line`)
    Snapshot {
        /// The snapshot as one line
        line: String,
    },
}

impl Message {
    /// Makes a message that sends a snapshot.
    pub fn snapshot<S: Wire>(snapshot: &Snapshot<S>) -> Message {
        Message::Snapshot {
            line: snapshot.to_line(),
        }
    }

    /// Takes the snapshot out of a message. `None` if the message is not a snapshot.
    pub fn into_snapshot<S: Wire>(self) -> Option<Result<Snapshot<S>, WireError>> {
        match self {
            Message::Snapshot { line } => Some(Snapshot::from_line(&line)),
            _ => None,
        }
    }
}

impl Wire for Message {
    fn encode(&self, w: &mut Writer) {
        match self {
            Message::Command {
                tick,
                player,
                seq,
                line,
            } => {
                w.word("cmd");
                tick.encode(w);
                player.0.encode(w);
                seq.encode(w);
                w.text(line);
            }
            Message::Done {
                tick,
                player,
                count,
            } => {
                w.word("done");
                tick.encode(w);
                player.0.encode(w);
                count.encode(w);
            }
            Message::Hash { tick, player, hash } => {
                w.word("hash");
                tick.encode(w);
                player.0.encode(w);
                hash.encode(w);
            }
            Message::Snapshot { line } => {
                w.word("snap");
                w.text(line);
            }
        }
    }

    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        let kind = r.text()?;
        match kind.as_str() {
            "cmd" => Ok(Message::Command {
                tick: Wire::decode(r)?,
                player: PlayerId(Wire::decode(r)?),
                seq: Wire::decode(r)?,
                line: r.text()?,
            }),
            "done" => Ok(Message::Done {
                tick: Wire::decode(r)?,
                player: PlayerId(Wire::decode(r)?),
                count: Wire::decode(r)?,
            }),
            "hash" => Ok(Message::Hash {
                tick: Wire::decode(r)?,
                player: PlayerId(Wire::decode(r)?),
                hash: Wire::decode(r)?,
            }),
            "snap" => Ok(Message::Snapshot { line: r.text()? }),
            _ => Err(WireError::BadWord {
                what: pick!("a message kind", "メッセージの種類"),
                word: kind,
            }),
        }
    }
}

impl<S: Wire> Wire for Snapshot<S> {
    fn encode(&self, w: &mut Writer) {
        self.tick.encode(w);
        self.state.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Snapshot::new(u64::decode(r)?, S::decode(r)?))
    }
}

/// A connection. It only sends one line of text and takes one that has arrived. It does not have to guarantee order
/// or delivery (loss is not handled).
pub trait Transport {
    /// Sends a line to everyone else (not to the sender)
    fn broadcast(&mut self, line: &str);
    /// Takes one line that has arrived (`None` if there is none; it does not wait)
    fn recv(&mut self) -> Option<String>;
}

/// A connection between `n` players within one process, for tests and samples.
#[derive(Debug)]
pub struct Loopback {
    me: usize,
    inboxes: Rc<RefCell<Vec<VecDeque<String>>>>,
}

impl Loopback {
    /// Creates the endpoints of `n` players, starting from number 0.
    pub fn group(n: usize) -> Vec<Loopback> {
        let inboxes = Rc::new(RefCell::new(vec![VecDeque::new(); n]));
        (0..n)
            .map(|me| Loopback {
                me,
                inboxes: Rc::clone(&inboxes),
            })
            .collect()
    }

    /// Reverses what has arrived, to simulate messages arriving out of order.
    pub fn reverse_inbox(&mut self) {
        let mut inboxes = self.inboxes.borrow_mut();
        let reversed: VecDeque<String> = inboxes[self.me].drain(..).rev().collect();
        inboxes[self.me] = reversed;
    }

    /// Adds an endpoint for a player who joins later.
    pub fn join(&mut self) -> Loopback {
        let mut inboxes = self.inboxes.borrow_mut();
        inboxes.push(VecDeque::new());
        Loopback {
            me: inboxes.len() - 1,
            inboxes: Rc::clone(&self.inboxes),
        }
    }
}

impl Transport for Loopback {
    fn broadcast(&mut self, line: &str) {
        for (i, inbox) in self.inboxes.borrow_mut().iter_mut().enumerate() {
            if i != self.me {
                inbox.push_back(line.to_string());
            }
        }
    }

    fn recv(&mut self) -> Option<String> {
        self.inboxes.borrow_mut()[self.me].pop_front()
    }
}

/// Why a received message could not be used. Communication continues; the caller decides what to do, such as logging.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum NetIssue {
    /// The message could not be read (a broken line)
    BadMessage(String),
    /// The command could not be read (an unknown command or a bad argument)
    BadCommand(String),
    /// The command was not accepted (late or duplicate)
    Rejected(RejectReason),
    /// A message from a player who is not in the game
    UnknownPlayer(PlayerId),
}

impl fmt::Display for NetIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetIssue::BadMessage(why) => write!(
                f,
                "{}",
                tr!("unreadable message: {why}", "読めない1通: {why}")
            ),
            NetIssue::BadCommand(why) => write!(
                f,
                "{}",
                tr!("unreadable command: {why}", "読めないコマンド: {why}")
            ),
            NetIssue::Rejected(why) => write!(
                f,
                "{}",
                tr!("rejected command: {why}", "受け付けなかったコマンド: {why}")
            ),
            NetIssue::UnknownPlayer(p) => write!(
                f,
                "{}",
                tr!(
                    "player {} is not in the game",
                    "参加者でないプレイヤー{}",
                    p.0
                )
            ),
        }
    }
}

/// A player's own hash, and the peers it has not been compared with yet.
struct Awaiting {
    hash: u64,
    players: BTreeSet<PlayerId>,
}

/// One player advancing in lockstep.
pub struct Lockstep<R: RuleSet, B, T> {
    runtime: B,
    transport: T,
    me: PlayerId,
    players: BTreeSet<PlayerId>,
    queue: CommandQueue<R>,
    /// The sending order of the next command
    seq: u32,
    /// The number of commands this player issued for the current tick
    sent_this_tick: u32,
    /// The tick for which this player already called `end_turn` (to avoid sending it twice)
    ended: Option<u64>,
    /// (tick, player) → number of commands
    done: BTreeMap<(u64, PlayerId), u32>,
    /// This player's hash for each tick after advancing. Dropped once compared with everyone
    own_hashes: BTreeMap<u64, Awaiting>,
    /// Hashes of other players that arrived early, for ticks this player has not reached
    early_hashes: BTreeMap<(u64, PlayerId), u64>,
    /// The first tick where the hashes differed
    desync: Option<u64>,
    _rules: PhantomData<R>,
}

impl<R: RuleSet, B: Runtime<R>, T: Transport> Lockstep<R, B, T>
where
    R::State: fmt::Debug,
{
    /// Creates a player starting from `runtime`. `players` is everyone, including this player.
    pub fn new(runtime: B, transport: T, me: PlayerId, players: &[PlayerId]) -> Self {
        let mut set: BTreeSet<PlayerId> = players.iter().copied().collect();
        set.insert(me);
        Self {
            runtime,
            transport,
            me,
            players: set,
            queue: CommandQueue::new(),
            seq: 0,
            sent_this_tick: 0,
            ended: None,
            done: BTreeMap::new(),
            own_hashes: BTreeMap::new(),
            early_hashes: BTreeMap::new(),
            desync: None,
            _rules: PhantomData,
        }
    }

    /// The runtime (to read the state and tick)
    pub fn runtime(&self) -> &B {
        &self.runtime
    }

    /// Borrows the runtime mutably, for operations that do not change the state, such as taking the differences out of a
    /// runtime wrapped in `delta::Tracked` (`drain_deltas`).
    ///
    /// Do not apply commands or advance steps through it. The state would differ from the other players' and be detected
    /// as a desync at the next tick's hash. Only [`Lockstep::try_advance`] advances the game.
    pub fn runtime_mut(&mut self) -> &mut B {
        &mut self.runtime
    }

    /// The connection (for example, to reorder arrivals in tests)
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Adds a player. Everyone must do this at the same tick.
    pub fn add_player(&mut self, player: PlayerId) {
        self.players.insert(player);
    }

    /// Issues a command for the current tick: puts it in this player's queue and sends it to everyone.
    /// Returns `false` if this player already called `end_turn` for the tick, because no more can be issued.
    pub fn command(&mut self, command: R::Command) -> bool {
        let tick = self.runtime.tick();
        if self.ended == Some(tick) {
            return false;
        }
        let line = R::format_command(&command);
        let cmd = PlayerCommand::new(tick, self.me, self.seq, command);
        if self.queue.submit(tick, cmd).is_err() {
            return false;
        }
        self.send(&Message::Command {
            tick,
            player: self.me,
            seq: self.seq,
            line,
        });
        self.seq += 1;
        self.sent_this_tick += 1;
        true
    }

    /// Announces that all commands for this tick have been issued.
    pub fn end_turn(&mut self) {
        let tick = self.runtime.tick();
        if self.ended == Some(tick) {
            return;
        }
        self.ended = Some(tick);
        let count = self.sent_this_tick;
        self.done.insert((tick, self.me), count);
        self.send(&Message::Done {
            tick,
            player: self.me,
            count,
        });
    }

    /// Takes in everything that has arrived. Returns what could not be used.
    pub fn poll(&mut self) -> Vec<NetIssue> {
        let mut issues = Vec::new();
        while let Some(line) = self.transport.recv() {
            match Message::from_line(&line) {
                Ok(message) => self.receive(message, &mut issues),
                Err(e) => issues.push(NetIssue::BadMessage(e.to_string())),
            }
        }
        issues
    }

    fn receive(&mut self, message: Message, issues: &mut Vec<NetIssue>) {
        let player = match &message {
            Message::Command { player, .. }
            | Message::Done { player, .. }
            | Message::Hash { player, .. } => Some(*player),
            Message::Snapshot { .. } => None,
        };
        if let Some(player) = player.filter(|p| !self.players.contains(p)) {
            issues.push(NetIssue::UnknownPlayer(player));
            return;
        }
        match message {
            Message::Command {
                tick,
                player,
                seq,
                line,
            } => match R::parse_line(&line) {
                Ok(command) => {
                    let cmd = PlayerCommand::new(tick, player, seq, command);
                    if let Err(e) = self.queue.submit(self.runtime.tick(), cmd) {
                        issues.push(NetIssue::Rejected(e));
                    }
                }
                Err(why) => issues.push(NetIssue::BadCommand(why.to_string())),
            },
            Message::Done {
                tick,
                player,
                count,
            } => {
                self.done.insert((tick, player), count);
            }
            Message::Hash { tick, player, hash } => {
                if tick > self.runtime.tick() {
                    self.early_hashes.insert((tick, player), hash);
                } else {
                    self.compare_hash(tick, player, hash);
                }
            }
            // 写しは参加の手順(`Message::into_snapshot`)で扱う。進行中の参加者は無視する
            Message::Snapshot { .. } => {}
        }
    }

    /// If everyone's `end_turn` and that many commands are there, advances one step and returns the events.
    /// Otherwise returns `None` and changes nothing. After advancing, sends the hash of the new tick to everyone.
    pub fn try_advance(&mut self) -> Option<Vec<R::Event>> {
        let tick = self.runtime.tick();
        let ready = self.players.iter().all(|&p| {
            self.done
                .get(&(tick, p))
                .is_some_and(|&count| self.queue.count_at(tick, p) >= count as usize)
        });
        if !ready {
            return None;
        }
        let events = self.queue.advance(&mut self.runtime);
        self.done.retain(|&(t, _), _| t > tick);
        self.seq = 0;
        self.sent_this_tick = 0;
        let new_tick = self.runtime.tick();
        let hash = state_hash(self.runtime.state());
        self.keep_hash(new_tick, hash);
        self.send(&Message::Hash {
            tick: new_tick,
            player: self.me,
            hash,
        });
        Some(events)
    }

    /// The first tick where the hash differed from another player's (`None` if there is no desync).
    /// It only judges by the hashes that have arrived; ticks without one are not compared.
    pub fn desync(&self) -> Option<u64> {
        self.desync
    }

    /// Remembers this player's hash of a tick with the peers to compare it with, and compares the ones that came early.
    fn keep_hash(&mut self, tick: u64, hash: u64) {
        let me = self.me;
        let players: BTreeSet<PlayerId> =
            self.players.iter().copied().filter(|&p| p != me).collect();
        if players.is_empty() {
            return;
        }
        self.own_hashes.insert(tick, Awaiting { hash, players });
        while let Some(entry) = self.early_hashes.first_entry() {
            let (at, player) = *entry.key();
            if at > tick {
                break;
            }
            let theirs = entry.remove();
            self.compare_hash(at, player, theirs);
        }
    }

    /// Compares another player's hash with this player's. Ticks this player does not have (before joining) are skipped.
    fn compare_hash(&mut self, tick: u64, player: PlayerId, theirs: u64) {
        let Some(own) = self.own_hashes.get_mut(&tick) else {
            return;
        };
        if own.hash != theirs {
            self.desync = Some(self.desync.map_or(tick, |t| t.min(tick)));
        }
        own.players.remove(&player);
        if own.players.is_empty() {
            self.own_hashes.remove(&tick);
        }
    }

    fn send(&mut self, message: &Message) {
        self.transport.broadcast(&message.to_line());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::ValueRuntime;
    use omochabox::Outcome;

    #[derive(Clone, PartialEq, Debug, Default)]
    pub struct Count(i32);

    #[omochabox::rules]
    pub mod rules {
        use super::*;

        #[rule(command)]
        pub fn add(state: Count, by: i32) -> Outcome<Count, ()> {
            Outcome::unchanged(Count(state.0 + by))
        }
    }

    type Peer = Lockstep<rules::Rules, ValueRuntime<rules::Rules>, Loopback>;

    const A: PlayerId = PlayerId(1);
    const B: PlayerId = PlayerId(2);
    const C: PlayerId = PlayerId(3);

    /// `players` のうち `A` だけを動かす(ほかの人の1通はテストが直接渡す)。
    fn alone(players: &[PlayerId]) -> Peer {
        let net = Loopback::group(1).remove(0);
        Lockstep::new(ValueRuntime::default(), net, A, players)
    }

    /// 全員が何も出さずに1ティック進める。
    fn tick(peer: &mut Peer) {
        let tick = peer.runtime().tick();
        peer.end_turn();
        for player in peer.players.clone() {
            let count = 0;
            peer.receive(
                Message::Done {
                    tick,
                    player,
                    count,
                },
                &mut Vec::new(),
            );
        }
        peer.try_advance().expect("揃っている");
    }

    fn hash(peer: &mut Peer, tick: u64, player: PlayerId, hash: u64) {
        peer.receive(Message::Hash { tick, player, hash }, &mut Vec::new());
    }

    #[test]
    fn 届く順によらず最初にずれたティックを返す() {
        let ok = state_hash(&Count(0));
        let mut peer = alone(&[A, B, C]);
        // 自分が進む前に届いた分は、進んだときに比べる
        hash(&mut peer, 3, B, ok + 1);
        assert_eq!(peer.desync(), None);
        for _ in 0..4 {
            tick(&mut peer);
        }
        assert_eq!(peer.desync(), Some(3));
        // 後から届いた、より前のティックのずれ
        hash(&mut peer, 4, C, ok + 1);
        assert_eq!(peer.desync(), Some(3));
        hash(&mut peer, 2, C, ok + 1);
        assert_eq!(peer.desync(), Some(2));
        hash(&mut peer, 1, C, ok);
        assert_eq!(peer.desync(), Some(2));
    }

    #[test]
    fn 比べ終わったハッシュは持ち続けない() {
        let ok = state_hash(&Count(0));
        let mut peer = alone(&[A, B, C]);
        for t in 1..=100 {
            hash(&mut peer, t, B, ok); // 先に届く人
            tick(&mut peer);
            assert_eq!(peer.own_hashes.len(), 1, "C の分を待っている");
            hash(&mut peer, t, C, ok); // 後から届く人
            assert!(peer.own_hashes.is_empty());
        }
        assert!(peer.early_hashes.is_empty());
        assert_eq!(peer.desync(), None);
    }

    #[test]
    fn 参加する前のティックのハッシュは比べない() {
        let net = Loopback::group(1).remove(0);
        let runtime = ValueRuntime::from_snapshot(Snapshot::new(10, Count(5)));
        let mut peer: Peer = Lockstep::new(runtime, net, A, &[A, B]);
        hash(&mut peer, 9, B, 0);
        hash(&mut peer, 10, B, 0);
        assert_eq!(peer.desync(), None);
        assert!(peer.early_hashes.is_empty());
    }
}
