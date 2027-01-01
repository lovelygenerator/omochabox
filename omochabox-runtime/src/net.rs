//! 最小のロックステップ通信。
//!
//! 全員が同じコマンド列を同じ順に適用すれば、決定論のルールは全員で同じ状態になる。
//! そのために必要な最小限の手順を、通信路(`Transport`)に依存しない形で持つ。
//!
//! # 手順(1ティックぶん)
//! 1. 各プレイヤーが、現在のティックに対するコマンドを `Lockstep::command` で出す(自分にも全員にも届く)
//! 2. 出し終えたら `Lockstep::end_turn`(「このティックのコマンドは N 個で全部」と伝える)
//! 3. `Lockstep::poll` で届いたものを取り込み、`Lockstep::try_advance` で
//!    **全員の `end_turn` と、その数だけのコマンドが揃っていれば** 並び順規則どおりに適用して1ステップ進める
//! 4. 進めたあとの状態ハッシュを全員に送り、互いのハッシュが食い違えば [`Lockstep::desync`] が最初のティックを返す
//!
//! 途中参加は、既存のプレイヤーが [`Message::snapshot`] を送り、参加者が [`Message::into_snapshot`] で受け取って
//! `ValueRuntime::from_snapshot` から始める。参加するティックと参加者の追加(`add_player`)は、
//! 全員が同じティックで行う約束(誰がいつ入れるかはゲーム側で決める)。
//!
//! # 通信路
//! [`Transport`] は「1行の文字列を全員に送る」「届いた1行を取る」だけ。ソケット・WebSocket・Steam などは
//! 利用者が実装する。テストと見本には、同じプロセス内でつなぐ [`Loopback`] がある。
//! 通信路は順序を保証しなくてよい(遅れや入れ替わりは、ティックとコマンド数で吸収する)。
//! 欠落(再送)と認証は扱わない。
//!
//! 隠れ情報を相手のプログラムから隠すには、正本をホストだけが持ち役割ごとの見え方を送る
//! [`Host`] / [`Client`] を使う(ルール集合が `omochabox::Observe` を実装しているとき)。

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

/// 通信で交換する1通。1行の文字列(`Wire`)になる。
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Message {
    /// コマンド: `format_command` の1行をそのまま運ぶ
    Command {
        /// 対象のティック
        tick: u64,
        /// 送信したプレイヤー
        player: PlayerId,
        /// プレイヤーごとの送信順
        seq: u32,
        /// `RuleSet::format_command` の1行
        line: String,
    },
    /// 「このティックの自分のコマンドは `count` 個で全部」
    Done {
        /// 対象のティック
        tick: u64,
        /// 送信したプレイヤー
        player: PlayerId,
        /// そのティックに出したコマンドの数
        count: u32,
    },
    /// 1ステップ進めた後(`tick` ステップ目)の状態ハッシュ
    Hash {
        /// 進めた後のティック
        tick: u64,
        /// 送信したプレイヤー
        player: PlayerId,
        /// `state_hash` の値
        hash: u64,
    },
    /// 途中参加用の状態の写し(`Snapshot::to_line` の1行)
    Snapshot {
        /// 写しの1行
        line: String,
    },
}

impl Message {
    /// 状態の写しを送る1通にする。
    pub fn snapshot<S: Wire>(snapshot: &Snapshot<S>) -> Message {
        Message::Snapshot {
            line: snapshot.to_line(),
        }
    }

    /// 写しの1通から状態の写しを取り出す。写しでなければ `None`。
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
                what: "メッセージの種類",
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

/// 通信路。1行の文字列を送り、届いた1行を取るだけ。順序・到達は保証しなくてよい(欠落は扱わない)。
pub trait Transport {
    /// 他の全員へ1行を送る(自分には送らない)
    fn broadcast(&mut self, line: &str);
    /// 届いている1行を取る(なければ `None`。待たない)
    fn recv(&mut self) -> Option<String>;
}

/// 同じプロセス内で `n` 人をつなぐ通信路(テスト・見本用)。
#[derive(Debug)]
pub struct Loopback {
    me: usize,
    inboxes: Rc<RefCell<Vec<VecDeque<String>>>>,
}

impl Loopback {
    /// `n` 人ぶんの端点を作る(0 番から)。
    pub fn group(n: usize) -> Vec<Loopback> {
        let inboxes = Rc::new(RefCell::new(vec![VecDeque::new(); n]));
        (0..n)
            .map(|me| Loopback {
                me,
                inboxes: Rc::clone(&inboxes),
            })
            .collect()
    }

    /// 届いている分の並びを逆にする(到着順が入れ替わる状況を作る)。
    pub fn reverse_inbox(&mut self) {
        let mut inboxes = self.inboxes.borrow_mut();
        let reversed: VecDeque<String> = inboxes[self.me].drain(..).rev().collect();
        inboxes[self.me] = reversed;
    }

    /// 後から参加する端点を足す。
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

/// 受け取った1通を取り込めなかった理由(通信は続ける。呼び出し側がログに出すなど判断する)。
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum NetIssue {
    /// 1通を読めなかった(壊れた行)
    BadMessage(String),
    /// コマンドを読めなかった(未知のコマンド・引数の誤り)
    BadCommand(String),
    /// コマンドを受け付けなかった(遅れ・重複)
    Rejected(RejectReason),
    /// 参加者でないプレイヤーからの1通
    UnknownPlayer(PlayerId),
}

impl fmt::Display for NetIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetIssue::BadMessage(why) => write!(f, "読めない1通: {why}"),
            NetIssue::BadCommand(why) => write!(f, "読めないコマンド: {why}"),
            NetIssue::Rejected(why) => write!(f, "受け付けなかったコマンド: {why}"),
            NetIssue::UnknownPlayer(p) => write!(f, "参加者でないプレイヤー{}", p.0),
        }
    }
}

/// 自分のハッシュと、まだ比べていない相手。
struct Awaiting {
    hash: u64,
    players: BTreeSet<PlayerId>,
}

/// ロックステップで進める1人ぶんの参加者。
pub struct Lockstep<R: RuleSet, B, T> {
    runtime: B,
    transport: T,
    me: PlayerId,
    players: BTreeSet<PlayerId>,
    queue: CommandQueue<R>,
    /// 次に出すコマンドの送信順
    seq: u32,
    /// 現在のティックに自分が出したコマンドの数
    sent_this_tick: u32,
    /// 自分が `end_turn` 済みのティック(`end_turn` の二重送信を避ける)
    ended: Option<u64>,
    /// (tick, player) → コマンド数
    done: BTreeMap<(u64, PlayerId), u32>,
    /// 自分の、進めた後のティックごとのハッシュ。全員の分と比べ終わったら捨てる
    own_hashes: BTreeMap<u64, Awaiting>,
    /// 自分がまだ進んでいないティックの、先に届いた他のプレイヤーのハッシュ
    early_hashes: BTreeMap<(u64, PlayerId), u64>,
    /// ハッシュが食い違った最初のティック
    desync: Option<u64>,
    _rules: PhantomData<R>,
}

impl<R: RuleSet, B: Runtime<R>, T: Transport> Lockstep<R, B, T>
where
    R::State: fmt::Debug,
{
    /// `runtime` から始める参加者を作る。`players` は自分を含む全員。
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

    /// ランタイム(状態・ティックの参照用)
    pub fn runtime(&self) -> &B {
        &self.runtime
    }

    /// ランタイムを書き換えられる形で借りる。`delta::Tracked` で包んだランタイムから
    /// 差分を取り出す(`drain_deltas`)ときなど、状態を変えない操作のために使う。
    ///
    /// ここからコマンドを当てたりステップを進めたりしないこと。ほかの参加者と状態が食い違い、
    /// 次のティックのハッシュで「ずれ」として検出される(進めるのは [`Lockstep::try_advance`] だけ)。
    pub fn runtime_mut(&mut self) -> &mut B {
        &mut self.runtime
    }

    /// 通信路(テストで到着順を入れ替えるときなど)
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// 参加者を足す。全員が同じティックで行うこと。
    pub fn add_player(&mut self, player: PlayerId) {
        self.players.insert(player);
    }

    /// 現在のティックに対するコマンドを出す(自分の待ち行列に入れ、全員へ送る)。
    /// すでに `end_turn` したティックには出せない(`false` を返す)。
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

    /// 「このティックのコマンドは全部出した」と伝える。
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

    /// 届いている分をすべて取り込む。取り込めなかったものを返す。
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

    /// 全員の `end_turn` と、その数ぶんのコマンドが揃っていれば、1ステップ進めてイベントを返す。
    /// 揃っていなければ `None`(何も変えない)。進めたら新しいティックのハッシュを全員に送る。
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

    /// 他のプレイヤーのハッシュと食い違った最初のティック(ずれがなければ `None`)。
    /// 届いているハッシュだけで判定する(まだ届いていないティックは比べない)。
    pub fn desync(&self) -> Option<u64> {
        self.desync
    }

    /// 進めたティックの自分のハッシュを、比べる相手と一緒に覚え、先に届いていた分と比べる。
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

    /// 他のプレイヤーのハッシュを自分のものと比べる。自分が持っていないティック(参加する前)は比べない。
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
