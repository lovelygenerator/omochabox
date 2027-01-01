//! 正本を持つ側(ホスト)が、役割ごとの見え方だけを送る通信([`Host`] / [`Client`])。
//!
//! ロックステップ([`Lockstep`](super::Lockstep))は全員が状態全体を持つので、隠れ情報を相手のプログラムから
//! 隠せない。こちらは正本の状態をホストだけが持ち、参加者には**その役割から見た状態**
//! ([`Observe::view`])と**その役割に見えたイベント**([`omochabox::Visibility::event_as`])だけを送る。
//!
//! # 手順
//! 1. ホストが参加者を役割つきで迎える(`join`)。参加者は [`Client::new`] で同じ役割を名乗る
//! 2. 参加者はコマンドを [`Client::command_line`] の1行にして送り、ホストは [`Host::receive`] で受け取る。
//!    ホストは読めない行・知らない参加者・その役割が出してはいけないコマンド([`Observe::may_issue`])を拒む
//! 3. ホストは受け取った順にコマンドを当て([`Host::apply`])、ティック制なら1ステップ進める([`Host::step`])
//! 4. [`Host::flush`] が参加者ごとの [`Update`](ティック・見え方・見えたイベント)を作る。参加者は
//!    [`Client::apply`] で受け取る。見え方とイベントが `Wire` を実装していれば、`Update` も1行の文字列になる
//!
//! 通信路は扱わない(1対1で行を運べればよい)。認証(参加者が名乗った役割が本当か)は扱わない。

use std::collections::BTreeMap;
use std::fmt;

use omochabox::wire::{Reader, Wire, WireError, Writer};
use omochabox::{Observe, ParseCommandError, RuleSet};

use crate::runtime::{Runtime, ValueRuntime};

/// ホストが振る参加者の番号(迎えた順に 1, 2, …)。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ClientId(pub u32);

/// ホストが参加者に送る1通: ティック・その役割から見た状態・前の1通から見えたイベント。
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub struct Update<V, E> {
    /// 送った時点のティック(進めたステップ数)
    pub tick: u64,
    /// その役割から見た状態
    pub view: V,
    /// 前の1通の後に起きた、その役割に見えたイベント(古い順。伏せた値は伏せたまま)
    pub events: Vec<E>,
}

impl<V, E> Update<V, E> {
    /// ティック・見え方・イベントから作る(受け取った側が組み立てるときに使う)。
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

/// 参加者と、その参加者への1通([`Host::flush`] の戻り値)。
pub type Outgoing<R> = (
    ClientId,
    Update<<R as Observe>::View, <R as RuleSet>::Event>,
);

/// ホストが届いた行を受け付けなかった理由。
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum HostError {
    /// 迎えていない参加者
    UnknownClient(ClientId),
    /// コマンドとして読めない行
    BadLine(ParseCommandError),
    /// その役割が出してはいけないコマンド(`Observe::may_issue` が偽)
    NotAllowed {
        /// 出した参加者の役割(名前)
        role: String,
        /// コマンドの1行
        command: String,
    },
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HostError::UnknownClient(id) => write!(f, "参加者 {} は迎えていません", id.0),
            HostError::BadLine(e) => write!(f, "コマンドとして読めません: {e}"),
            HostError::NotAllowed { role, command } => {
                write!(f, "役割 {role} はコマンド「{command}」を出せません")
            }
        }
    }
}

impl std::error::Error for HostError {}

struct Guest<R: Observe> {
    role: R::Role,
    /// 前の1通の後に見えたイベント
    seen: Vec<R::Event>,
    /// 前に送った見え方(変わらなければ、イベントがない限り送らない)
    sent: Option<R::View>,
}

/// 正本の状態を持ち、参加者ごとに見え方だけを送るホスト。
pub struct Host<R: Observe> {
    runtime: ValueRuntime<R>,
    guests: BTreeMap<ClientId, Guest<R>>,
    next: u32,
    /// 受け取った順のコマンド
    pending: Vec<R::Command>,
}

impl<R: Observe> Host<R>
where
    R::Event: Clone,
{
    /// 正本の状態から始める。
    pub fn new(state: R::State) -> Self {
        Self {
            runtime: ValueRuntime::from_state(state),
            guests: BTreeMap::new(),
            next: 1,
            pending: Vec::new(),
        }
    }

    /// 役割 `role` の参加者を迎え、番号を返す。次の [`flush`](Self::flush) で今の見え方が届く。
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

    /// 参加者を送り出す。
    pub fn leave(&mut self, client: ClientId) {
        self.guests.remove(&client);
    }

    /// 参加者の役割
    pub fn role(&self, client: ClientId) -> Option<&R::Role> {
        self.guests.get(&client).map(|g| &g.role)
    }

    /// 参加者から届いた1行(`format_command` の書式)を受け取り、当てる順に並べる。
    ///
    /// # Errors
    ///
    /// 迎えていない参加者(`UnknownClient`)、読めない行(`BadLine`)、その役割が出してはいけない
    /// コマンド(`NotAllowed`)のとき。どれも状態を変えない。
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

    /// ホスト自身がコマンドを出す(開始・仕込みなど、どの役割にも出させないもの)。確かめずに当てる順に並べる。
    pub fn command(&mut self, command: R::Command) {
        self.pending.push(command);
    }

    /// 並べたコマンドを受け取った順に当てる(ターン制。ステップは進めない)。
    /// 仕込みのコマンド(`#[rule(command, staging)]`)から出たイベントは、参加者には見せない(審判だけ)。
    pub fn apply(&mut self) {
        for command in std::mem::take(&mut self.pending) {
            let staged = R::is_staging(&command);
            let events = self.runtime.command(command);
            if !staged {
                self.share(&events);
            }
        }
    }

    /// 並べたコマンドを当ててから1ステップ進める(ティック制)。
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

    /// 参加者ごとの1通を作る。前の1通から見え方が変わらず、見えたイベントもない参加者には作らない。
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

    /// 正本のランタイム(審判の視点。参加者には送らない)
    pub fn runtime(&self) -> &ValueRuntime<R> {
        &self.runtime
    }
}

/// ホストから見え方を受け取る参加者の側。状態全体は持たない。
pub struct Client<R: Observe> {
    role: R::Role,
    tick: u64,
    view: Option<R::View>,
    events: Vec<R::Event>,
}

impl<R: Observe> Client<R> {
    /// 役割 `role` の参加者(ホストの `join` と同じ役割)。
    pub fn new(role: R::Role) -> Self {
        Self {
            role,
            tick: 0,
            view: None,
            events: Vec::new(),
        }
    }

    /// 自分の役割
    pub fn role(&self) -> &R::Role {
        &self.role
    }

    /// 送るコマンドの1行(`format_command`)
    pub fn command_line(&self, command: &R::Command) -> String {
        R::format_command(command)
    }

    /// ホストからの1通を受け取る。
    pub fn apply(&mut self, update: Update<R::View, R::Event>) {
        self.tick = update.tick;
        self.view = Some(update.view);
        self.events.extend(update.events);
    }

    /// 最後に受け取ったティック
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// 最後に受け取った見え方(まだ1通も受け取っていなければ `None`)
    pub fn view(&self) -> Option<&R::View> {
        self.view.as_ref()
    }

    /// 受け取ったイベントを取り出す(取り出した分は消える。画面・遊び手が使う)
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
