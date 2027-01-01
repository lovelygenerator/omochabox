//! 差分で状態を追うランタイム。
//!
//! - [`Tracked`] : 別のランタイムを包み、コマンド・ステップのたびに「状態がどう変わったか」(差分)を溜める
//! - [`Replica`] : 差分だけを受け取って状態を再現する写し。ルールを持たず、`Runtime` でもない
//!
//! 使いどころ: 大きな状態の全体を毎回送る・投影する代わりに、変わった部分だけを渡したいとき
//! (通信の差分更新、ECS・描画側の写しの更新)。
//! ルールの実行そのものは従来どおり「状態を値で受けて値で返す」ので、通常の `ValueRuntime` には影響しない。
//!
//! 状態の型に [`omochabox::Diff`] を実装する。差分の求め方(どの粒度で比べるか)は状態ごとに決める。

use crate::runtime::Runtime;
use omochabox::{Diff, RuleSet};
use std::marker::PhantomData;

/// 別のランタイムを包み、状態の変化を差分として溜めるランタイム。
///
/// 内部に「前回の状態の写し」を1つ持つ(初期化と、`Diff::apply` による更新のみ。毎回の複製はしない)。
pub struct Tracked<R: RuleSet, B>
where
    R::State: Diff + Clone,
{
    inner: B,
    shadow: R::State,
    deltas: Vec<<R::State as Diff>::Delta>,
    _rules: PhantomData<R>,
}

impl<R: RuleSet, B: Runtime<R>> Tracked<R, B>
where
    R::State: Diff + Clone,
{
    /// `inner` を包む。差分は現在の状態からの変化だけを溜める。
    pub fn new(inner: B) -> Self {
        let shadow = inner.state().clone();
        Self {
            inner,
            shadow,
            deltas: Vec::new(),
            _rules: PhantomData,
        }
    }

    /// 溜まった差分を古い順に取り出す(取り出すと空になる)。
    pub fn drain_deltas(&mut self) -> Vec<<R::State as Diff>::Delta> {
        std::mem::take(&mut self.deltas)
    }

    fn track(&mut self) {
        if let Some(delta) = Diff::diff(&self.shadow, self.inner.state()) {
            self.shadow.apply(&delta);
            self.deltas.push(delta);
        }
    }
}

impl<R: RuleSet, B: Runtime<R>> Runtime<R> for Tracked<R, B>
where
    R::State: Diff + Clone,
{
    fn command(&mut self, command: R::Command) -> Vec<R::Event> {
        let events = self.inner.command(command);
        self.track();
        events
    }

    fn step(&mut self) -> Vec<R::Event> {
        let events = self.inner.step();
        self.track();
        events
    }

    fn tick(&self) -> u64 {
        self.inner.tick()
    }

    fn state(&self) -> &R::State {
        self.inner.state()
    }
}

/// 差分だけを受け取って状態を再現する写し(クライアント側・描画側用)。ルールは実行しない。
#[derive(Clone, Debug)]
pub struct Replica<S> {
    state: S,
    tick: u64,
}

impl<S: Diff> Replica<S> {
    /// 写しの元になる状態とティックから作る(途中参加ではスナップショットから)。
    pub fn new(state: S, tick: u64) -> Self {
        Self { state, tick }
    }

    /// 差分を当てる。
    pub fn apply(&mut self, delta: &S::Delta) {
        self.state.apply(delta);
    }

    /// 差分をまとめて当て、ティックを `tick` にする(1ステップ分の更新を受け取ったとき)。
    pub fn apply_frame(&mut self, tick: u64, deltas: &[S::Delta]) {
        for delta in deltas {
            self.state.apply(delta);
        }
        self.tick = tick;
    }

    /// 現在の状態(読み取り専用)。
    pub fn state(&self) -> &S {
        &self.state
    }

    /// 反映済みのティック。
    pub fn tick(&self) -> u64 {
        self.tick
    }
}
