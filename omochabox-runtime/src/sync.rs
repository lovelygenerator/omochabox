//! オンライン対応の土台: 同じコマンド列から全員が同じ状態になるための部品。
//!
//! - `PlayerCommand` / `CommandQueue` : プレイヤー・ティックつきのコマンドと、同ティック内の並び順規則
//! - `state_hash` / `first_desync`    : 状態ハッシュによる非同期(ずれ)の検出
//! - `Snapshot`                       : 途中参加・巻き戻し用の状態の写し
//!
//! 通信そのものは扱わない。コマンドの送受信は `RuleSet::format_command` / `parse_command` の1行を使う。
//!
//! # 並び順規則
//! 同じティックに届いたコマンドは **(プレイヤー番号, そのプレイヤー内の送信順)** の昇順で適用する。
//! 届いた順には依存しない(ネットワークの到着順が人によって違っても結果が揃う)。
//! 適用はそのティックの `step` の **前**。ティック T のコマンドは「T ステップ進んだ状態」に対して与える。

use crate::runtime::Runtime;
use omochabox::RuleSet;
use std::collections::BTreeMap;
use std::fmt;

/// プレイヤー番号。並び順規則で小さい番号が先に適用される。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PlayerId(pub u32);

/// プレイヤー・ティック・送信順つきのコマンド。
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PlayerCommand<C> {
    /// このティック(= 進めたステップ数)の状態に対して与える。
    pub tick: u64,
    /// 送信したプレイヤー
    pub player: PlayerId,
    /// プレイヤーごとの送信順(0 から)。同ティックの同プレイヤー内の並びを決める。
    pub seq: u32,
    /// 与えるコマンド
    pub command: C,
}

/// コマンドを受け付けられなかった。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum RejectReason {
    /// すでに進んだティックのコマンド(遅れて届いた)。
    TooLate {
        /// コマンドのティック
        tick: u64,
        /// 現在のティック
        now: u64,
    },
    /// 同じ (tick, player, seq) がすでにある。
    Duplicate,
}

impl fmt::Display for RejectReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RejectReason::TooLate { tick, now } => {
                write!(f, "ティック{tick}のコマンドは遅すぎます(現在{now})")
            }
            RejectReason::Duplicate => write!(f, "同じコマンドがすでにあります"),
        }
    }
}

impl std::error::Error for RejectReason {}

impl<C> PlayerCommand<C> {
    /// ティック・プレイヤー・送信順つきのコマンドを作る。
    pub fn new(tick: u64, player: PlayerId, seq: u32, command: C) -> Self {
        Self {
            tick,
            player,
            seq,
            command,
        }
    }
}

/// ティックごとに並べ替えて適用するコマンドの待ち行列(ロックステップ用)。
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
    /// 空のキューを作る
    pub fn new() -> Self {
        Self::default()
    }

    /// 受け取ったコマンドを待ち行列に入れる。`now` はランタイムの現在のティック。
    ///
    /// # Errors
    ///
    /// `now` より前のティックのコマンド(`TooLate`)か、同じ (tick, player, seq) がすでにある(`Duplicate`)とき。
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

    /// まだ適用していないコマンドの数。
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// あるティックの、あるプレイヤーの保留中のコマンドの数(全員のコマンドが揃ったかの確認用)。
    pub fn count_at(&self, tick: u64, player: PlayerId) -> usize {
        self.pending
            .range((tick, player, 0)..=(tick, player, u32::MAX))
            .count()
    }

    /// 保留中のコマンドがなければ `true`
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// 現在のティックのコマンドを並び順規則どおりに適用し、そのあと1ステップ進める。
    /// 返すイベントは コマンド分 → ステップ分 の順。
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

/// FNV-1a 64bit。標準ライブラリの `DefaultHasher` は版をまたぐと値が変わりうるため使わない。
/// 同じ入力は版をまたいでも同じ値になる(通信で交換するハッシュの前提なので、変えない)。
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = Fnv1a64::new();
    hash.update(bytes);
    hash.0
}

/// [`fnv1a64`] の途中の値。整形の書き込み先にすると、文字列を作らずに表記のハッシュを求められる。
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

/// 状態のハッシュ。`Debug` 表記から求める。
///
/// ルールは `HashMap` / `HashSet` を使わない決定論の規約なので、同じ状態なら同じ表記になる。
/// 状態が `Debug` の出力に全部の値を出していること(手書きの `Debug` で省いていないこと)が前提。
#[allow(clippy::missing_panics_doc)] // 書き込み先は失敗しない(`Debug` の実装が誤りを返したときだけ)
pub fn state_hash<S: fmt::Debug>(state: &S) -> u64 {
    let mut hash = Fnv1a64::new();
    fmt::write(&mut hash, format_args!("{state:?}")).expect("Debug の実装が誤りを返しました");
    hash.0
}

/// ティックごとのハッシュ列 2 つを比べ、最初にずれたティックを返す。
/// 片方にしかないティックは比べない。ずれがなければ `None`。
pub fn first_desync(a: &[(u64, u64)], b: &[(u64, u64)]) -> Option<u64> {
    let b: BTreeMap<u64, u64> = b.iter().copied().collect();
    a.iter()
        .filter(|(tick, hash)| b.get(tick).is_some_and(|other| other != hash))
        .map(|(tick, _)| *tick)
        .min()
}

/// ある時点の状態の写し。巻き戻し・途中参加に使う。
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Snapshot<S> {
    /// 写した時点のティック(進めたステップ数)
    pub tick: u64,
    /// 写した時点の状態
    pub state: S,
}

impl<S> Snapshot<S> {
    /// ティックと状態から写しを作る(受け取った側が組み立てるときに使う)。
    pub fn new(tick: u64, state: S) -> Self {
        Self { tick, state }
    }
}

impl<S: fmt::Debug> Snapshot<S> {
    /// 受け取った側が自分の状態と照合するためのハッシュ。
    pub fn hash(&self) -> u64 {
        state_hash(&self.state)
    }
}

/// 巻き戻し(ロールバック)つきの進め役。遅れて届いたコマンドを、そのティックの写しからやり直して取り込む。
///
/// - ティックごとの始まり(コマンドの前)の写しを、直近 `window` ティック分だけ持つ
/// - コマンドは [`submit`](Self::submit) で渡す。今より後のティックは待ち、今より前でも
///   `window` の内ならやり直しの印を付ける。どちらも [`advance`](Self::advance) で取り込む
/// - 届くまでのコマンドは「なかった」ものとして進める(押しっぱなしの入力を状態に持つゲームなら、
///   これがそのまま「前の入力のまま」の予測になる)
/// - 同じティックのコマンドの並びは [`CommandQueue`] と同じ (プレイヤー番号, 送信順) の昇順
///
/// やり直しは写しと決定論だけで行うので、最初から正しいコマンドで進めた結果と一致する。
/// やり直した区間のイベントは返さない(表示はやり直した後の状態から作り直す)。
pub struct Rollback<R: RuleSet> {
    runtime: crate::runtime::ValueRuntime<R>,
    window: u64,
    /// ティックの始まりの写し(古い順。最後が今のティックより1つ前まで)
    snapshots: std::collections::VecDeque<Snapshot<R::State>>,
    /// 取り込んだ・これから取り込むコマンド(window より古いものは捨てる)
    known: BTreeMap<(u64, PlayerId, u32), R::Command>,
    /// やり直しが要る最も古いティック
    dirty: Option<u64>,
    last: Option<u64>,
    resimulated: u64,
}

impl<R: RuleSet> Rollback<R>
where
    R::State: Clone,
{
    /// 状態から作る(ティック 0)。`window` は遅れて届いたコマンドを受け付ける、さかのぼれるティック数。
    pub fn new(state: R::State, window: u64) -> Self {
        Self::from_snapshot(Snapshot::new(0, state), window)
    }

    /// 写しの時点から始める(途中参加)。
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

    /// 今のティック(進めたステップ数)
    pub fn tick(&self) -> u64 {
        self.runtime.tick()
    }

    /// 今の状態(届いていないコマンドは「なかった」ものとした予測)
    pub fn state(&self) -> &R::State {
        self.runtime.state()
    }

    /// 今の状態の写し
    pub fn snapshot(&self) -> Snapshot<R::State> {
        self.runtime.snapshot()
    }

    /// 持っている写しのうち、ティック `tick` の始まり(コマンドの前)のもの。
    /// `window` より古いティックは確定した状態として、ずれの検出(`state_hash`)に使える。
    pub fn snapshot_at(&self, tick: u64) -> Option<&Snapshot<R::State>> {
        let first = self.snapshots.front()?.tick;
        self.snapshots
            .get(usize::try_from(tick.checked_sub(first)?).ok()?)
    }

    /// 受け付けるコマンドの最も古いティック
    pub fn oldest(&self) -> u64 {
        let start = self.snapshots.front().map_or(self.tick(), |s| s.tick);
        start.max(self.tick().saturating_sub(self.window))
    }

    /// コマンドを渡す。今のティック以降なら待ち、`window` の内の過去ならやり直しの印を付ける。
    ///
    /// # Errors
    ///
    /// `window` より古い(写しが残っていない)ティック(`TooLate`)か、同じ (tick, player, seq) がすでにある(`Duplicate`)とき。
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

    /// 遅れて届いたコマンドがあれば、その最も古いティックからやり直してから、今のティックのコマンドを
    /// 適用して1ステップ進める。返すのは今のティックのイベント(コマンド分 → ステップ分)。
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

    /// 直前の [`advance`](Self::advance) でやり直した最初のティック(やり直さなければ `None`)
    pub fn last_rollback(&self) -> Option<u64> {
        self.last
    }

    /// これまでにやり直したティックの数の合計(計測用)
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
