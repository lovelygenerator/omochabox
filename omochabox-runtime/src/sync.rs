//! The groundwork for online play: parts that let everyone reach the same state from the same commands.
//!
//! - `PlayerCommand` / `CommandQueue`: commands with a player and a tick, and the order within a tick
//! - `state_hash` / `first_desync`: detecting a desync with state hashes
//! - `Snapshot`: a copy of the state for joining late and rolling back
//!
//! Communication itself is not handled here. Send and receive commands as the lines of `RuleSet::format_command` /
//! `parse_command`.
//!
//! # Order of commands
//! Commands that arrive for the same tick are applied in ascending order of **(player number, sending order within the
//! player)**. The order of arrival does not matter, so the result is the same even if the network delivers them in a
//! different order to each player. They are applied **before** the `step` of that tick: a command for tick T applies to
//! the state after T steps.

use crate::runtime::Runtime;
use omochabox::__tr as tr;
use omochabox::RuleSet;
use std::collections::BTreeMap;
use std::fmt;

/// A player number. Smaller numbers are applied first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PlayerId(pub u32);

/// A command with its player, tick and sending order.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PlayerCommand<C> {
    /// It applies to the state at this tick (the number of steps taken).
    pub tick: u64,
    /// The player who sent it
    pub player: PlayerId,
    /// The sending order within the player, from 0. It decides the order within the same tick and player.
    pub seq: u32,
    /// The command
    pub command: C,
}

/// A command could not be accepted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum RejectReason {
    /// The command is for a tick that has already passed (it arrived late).
    TooLate {
        /// The tick of the command
        tick: u64,
        /// The current tick
        now: u64,
    },
    /// There is already one with the same (tick, player, seq).
    Duplicate,
}

impl fmt::Display for RejectReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RejectReason::TooLate { tick, now } => {
                write!(
                    f,
                    "{}",
                    tr!(
                        "the command for tick {tick} is too late (now at {now})",
                        "ティック{tick}のコマンドは遅すぎます(現在{now})"
                    )
                )
            }
            RejectReason::Duplicate => write!(
                f,
                "{}",
                tr!(
                    "the same command is already there",
                    "同じコマンドがすでにあります"
                )
            ),
        }
    }
}

impl std::error::Error for RejectReason {}

impl<C> PlayerCommand<C> {
    /// Creates a command with its tick, player and sending order.
    pub fn new(tick: u64, player: PlayerId, seq: u32, command: C) -> Self {
        Self {
            tick,
            player,
            seq,
            command,
        }
    }
}

/// A queue that sorts commands by tick before applying them, for lockstep.
pub struct CommandQueue<R: RuleSet> {
    // キーが (tick, player, seq) なので、走査順がそのまま並び順規則になる。
    pending: BTreeMap<(u64, PlayerId, u32), R::Command>,
}

impl<R: RuleSet> Default for CommandQueue<R> {
    fn default() -> Self {
        Self {
            pending: BTreeMap::new(),
        }
    }
}

impl<R: RuleSet> CommandQueue<R> {
    /// Creates an empty queue
    pub fn new() -> Self {
        Self::default()
    }

    /// Puts a received command in the queue. `now` is the runtime's current tick.
    ///
    /// # Errors
    ///
    /// If the command is for a tick before `now` (`TooLate`), or there is already one with the same (tick, player, seq)
    /// (`Duplicate`).
    pub fn submit(&mut self, now: u64, cmd: PlayerCommand<R::Command>) -> Result<(), RejectReason> {
        if cmd.tick < now {
            return Err(RejectReason::TooLate {
                tick: cmd.tick,
                now,
            });
        }
        let key = (cmd.tick, cmd.player, cmd.seq);
        if self.pending.contains_key(&key) {
            return Err(RejectReason::Duplicate);
        }
        self.pending.insert(key, cmd.command);
        Ok(())
    }

    /// The number of commands not applied yet.
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// The number of pending commands of a player for a tick (to check whether everyone's commands are there).
    pub fn count_at(&self, tick: u64, player: PlayerId) -> usize {
        self.pending
            .range((tick, player, 0)..=(tick, player, u32::MAX))
            .count()
    }

    /// `true` if there are no pending commands
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Applies the commands of the current tick in the defined order, then advances one step.
    /// Returns the events of the commands, followed by the events of the step.
    pub fn advance<B: Runtime<R>>(&mut self, runtime: &mut B) -> Vec<R::Event> {
        let now = runtime.tick();
        let mut events = Vec::new();
        while let Some(entry) = self.pending.first_entry() {
            if entry.key().0 > now {
                break;
            }
            // tick < now のものは submit が弾くので、ここでは tick == now のみ。
            events.extend(runtime.command(entry.remove()));
        }
        events.extend(runtime.step());
        events
    }
}

/// FNV-1a, 64 bits. The standard library's `DefaultHasher` is not used, because its values may change between versions.
/// The same input gives the same value in every version; this does not change, because hashes are exchanged over the
/// network.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = Fnv1a64::new();
    hash.update(bytes);
    hash.0
}

/// A running value of [`fnv1a64`]. Formatting into it hashes the output without building a string.
struct Fnv1a64(u64);

impl Fnv1a64 {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn update(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

impl fmt::Write for Fnv1a64 {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.update(s.as_bytes());
        Ok(())
    }
}

/// The hash of a state, computed from its `Debug` output.
///
/// By convention rules do not use `HashMap` / `HashSet`, so the same state always prints the same way. This relies on
/// `Debug` printing every value of the state (a hand-written `Debug` must not leave any out).
#[allow(clippy::missing_panics_doc)] // 書き込み先は失敗しない(`Debug` の実装が誤りを返したときだけ)
pub fn state_hash<S: fmt::Debug>(state: &S) -> u64 {
    let mut hash = Fnv1a64::new();
    fmt::write(&mut hash, format_args!("{state:?}"))
        .expect("the Debug implementation returned an error");
    hash.0
}

/// Compares two lists of hashes per tick and returns the first tick where they differ.
/// Ticks that only one of them has are not compared. `None` if there is no difference.
pub fn first_desync(a: &[(u64, u64)], b: &[(u64, u64)]) -> Option<u64> {
    let b: BTreeMap<u64, u64> = b.iter().copied().collect();
    a.iter()
        .filter(|(tick, hash)| b.get(tick).is_some_and(|other| other != hash))
        .map(|(tick, _)| *tick)
        .min()
}

/// A copy of the state at some moment, for rolling back and joining late.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Snapshot<S> {
    /// The tick when it was taken (the number of steps taken)
    pub tick: u64,
    /// The state when it was taken
    pub state: S,
}

impl<S> Snapshot<S> {
    /// Creates a snapshot from a tick and a state (for the receiving side to put it together).
    pub fn new(tick: u64, state: S) -> Self {
        Self { tick, state }
    }
}

impl<S: fmt::Debug> Snapshot<S> {
    /// A hash the receiver can compare with its own state.
    pub fn hash(&self) -> u64 {
        state_hash(&self.state)
    }
}

/// Advances a game with rollback. A command that arrives late is applied by starting again from the snapshot of its
/// tick.
///
/// - It keeps the snapshots from the start of each of the last `window` ticks (before their commands)
/// - Pass commands with [`submit`](Self::submit). Those for later ticks wait; those for earlier ticks within `window`
///   mark a place to start again from. [`advance`](Self::advance) takes in both
/// - Until a command arrives, the game goes on as if it did not exist. In a game that keeps held-down input in its
///   state, that amounts to predicting "the same input as before"
/// - Commands of the same tick are in the same order as in [`CommandQueue`]: ascending (player number, sending order)
///
/// Re-simulating uses only the snapshot and determinism, so the result equals the one with the right commands from the
/// start. Events of the re-simulated ticks are not returned; rebuild the display from the state afterwards.
pub struct Rollback<R: RuleSet> {
    runtime: crate::runtime::ValueRuntime<R>,
    window: u64,
    /// Snapshots from the start of each tick (oldest first; the last one is for the tick before the current one)
    snapshots: std::collections::VecDeque<Snapshot<R::State>>,
    /// Commands already or yet to be taken in (those older than the window are dropped)
    known: BTreeMap<(u64, PlayerId, u32), R::Command>,
    /// The oldest tick that has to be simulated again
    dirty: Option<u64>,
    last: Option<u64>,
    resimulated: u64,
}

impl<R: RuleSet> Rollback<R>
where
    R::State: Clone,
{
    /// Creates one from a state, at tick 0. `window` is how many ticks back a late command is accepted.
    pub fn new(state: R::State, window: u64) -> Self {
        Self::from_snapshot(Snapshot::new(0, state), window)
    }

    /// Starts from a snapshot (joining late).
    pub fn from_snapshot(snapshot: Snapshot<R::State>, window: u64) -> Self {
        Self {
            runtime: crate::runtime::ValueRuntime::from_snapshot(snapshot),
            window,
            snapshots: std::collections::VecDeque::new(),
            known: BTreeMap::new(),
            dirty: None,
            last: None,
            resimulated: 0,
        }
    }

    /// The current tick (the number of steps taken)
    pub fn tick(&self) -> u64 {
        self.runtime.tick()
    }

    /// The current state (a prediction that treats commands that have not arrived as nonexistent)
    pub fn state(&self) -> &R::State {
        self.runtime.state()
    }

    /// A snapshot of the current state
    pub fn snapshot(&self) -> Snapshot<R::State> {
        self.runtime.snapshot()
    }

    /// The snapshot held for the start of `tick`, before its commands.
    /// Ticks older than `window` are final, so their states can be used to detect a desync (`state_hash`).
    pub fn snapshot_at(&self, tick: u64) -> Option<&Snapshot<R::State>> {
        let first = self.snapshots.front()?.tick;
        self.snapshots
            .get(usize::try_from(tick.checked_sub(first)?).ok()?)
    }

    /// The oldest tick for which commands are accepted
    pub fn oldest(&self) -> u64 {
        let start = self.snapshots.front().map_or(self.tick(), |s| s.tick);
        start.max(self.tick().saturating_sub(self.window))
    }

    /// Passes a command. One for the current tick or later waits, and one for the past within `window` marks a place to
    /// start again from.
    ///
    /// # Errors
    ///
    /// If the tick is older than `window`, so that no snapshot is left (`TooLate`), or there is already one with the same
    /// (tick, player, seq) (`Duplicate`).
    pub fn submit(&mut self, cmd: PlayerCommand<R::Command>) -> Result<(), RejectReason> {
        let now = self.tick();
        if cmd.tick < self.oldest() {
            return Err(RejectReason::TooLate {
                tick: cmd.tick,
                now,
            });
        }
        let key = (cmd.tick, cmd.player, cmd.seq);
        if self.known.contains_key(&key) {
            return Err(RejectReason::Duplicate);
        }
        self.known.insert(key, cmd.command);
        if cmd.tick < now {
            self.dirty = Some(self.dirty.map_or(cmd.tick, |d| d.min(cmd.tick)));
        }
        Ok(())
    }

    /// If commands arrived late, simulates again from the oldest of their ticks. Then applies the commands of the current
    /// tick and advances one step. Returns the events of the current tick: those of the commands, then those of the step.
    pub fn advance(&mut self) -> Vec<R::Event> {
        self.last = None;
        if let Some(from) = self.dirty.take() {
            self.resimulate(from);
        }
        let now = self.tick();
        self.snapshots.push_back(self.runtime.snapshot());
        let mut events = Vec::new();
        for command in self.commands_at(now) {
            events.extend(Runtime::command(&mut self.runtime, command));
        }
        events.extend(Runtime::step(&mut self.runtime));
        self.forget();
        events
    }

    /// The first tick simulated again by the last [`advance`](Self::advance) (`None` if there was none)
    pub fn last_rollback(&self) -> Option<u64> {
        self.last
    }

    /// The total number of ticks simulated again so far (for measurement)
    pub fn resimulated(&self) -> u64 {
        self.resimulated
    }

    fn commands_at(&self, tick: u64) -> Vec<R::Command> {
        self.known
            .range((tick, PlayerId(0), 0)..=(tick, PlayerId(u32::MAX), u32::MAX))
            .map(|(_, c)| c.clone())
            .collect()
    }

    fn resimulate(&mut self, from: u64) {
        let now = self.tick();
        let Some(first) = self.snapshots.front().map(|s| s.tick) else {
            return;
        };
        let index = (from - first) as usize;
        let start = self.snapshots[index].clone();
        let mut again = crate::runtime::ValueRuntime::<R>::from_snapshot(start);
        for t in from..now {
            if t > from {
                self.snapshots[(t - first) as usize] = again.snapshot(); // `from` の写しはそのまま使える
            }
            for command in self.commands_at(t) {
                Runtime::command(&mut again, command);
            }
            Runtime::step(&mut again);
        }
        self.runtime = again;
        self.last = Some(from);
        self.resimulated += now - from;
    }

    fn forget(&mut self) {
        let oldest = self.oldest();
        while self.snapshots.front().is_some_and(|s| s.tick < oldest) {
            self.snapshots.pop_front();
        }
        while let Some(entry) = self.known.first_entry() {
            if entry.key().0 >= oldest {
                break;
            }
            entry.remove();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 状態のハッシュは_debug_表記の_fnv1a_と同じ値になる() {
        let state = (vec![Some("赤 \"チーム\""), None], [1u8, 2], -3i64);
        assert_eq!(state_hash(&state), fnv1a64(format!("{state:?}").as_bytes()));
        // 値そのものも変えない(版の違う相手とずれないため)
        assert_eq!(state_hash(&1u8), 0xaf63_ac4c_8601_9afc);
    }
}
