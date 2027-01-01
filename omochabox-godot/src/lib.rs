//! omochabox のルールを Godot の中で動かすブリッジ(GDExtension)。
//!
//! 考え方: **状態の正本は `Runtime` が値で持ち、Godot のノードは表示用の写し**。
//! Godot 側から状態を書き換えず、変更はコマンドだけで行う(決定論とリプレイを守るため)。
//! ルールは Rust、画面・入力・音は Godot(シーンと GDScript)に置く。
//!
//! - [`Host`]    : `Runtime` を持ち、コマンドの1行を溜めて区切りで当てる。Godot の型を使わない
//! - [`Present`] : イベントと状態を、GDScript が読む `Dictionary` にする(利用者が書く)
//! - [`PresentAs`] : 役割から見た状態を渡す(隠れ情報のあるゲームだけ)
//!
//! `#[derive(GodotClass)]` は型引数を持てないので、Godot に見せるクラスはゲームごとに薄く書く
//! (`examples/frog`)。
//!
//! ```text
//! #[derive(GodotClass)]
//! #[class(base = Node, init)]
//! struct FrogSim { host: Host<Rules>, base: Base<Node> }
//!
//! #[godot_api]
//! impl FrogSim {
//!     #[signal]
//!     fn rule_event(kind: StringName, data: VarDictionary);
//!     #[func]
//!     fn submit(&mut self, line: GString) -> GString { message(self.host.submit(&line.to_string())) }
//!     #[func]
//!     fn step(&mut self) {
//!         for e in self.host.step() {
//!             self.signals().rule_event().emit(&FrogView::kind(&e), &FrogView::event(&e));
//!         }
//!     }
//! }
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::VecDeque;
use std::fmt::{Debug, Display};
use std::marker::PhantomData;

use godot::builtin::{GString, StringName, VarDictionary};
use omochabox::{ParseCommandError, RuleSet, Visibility};
use omochabox_runtime::scenario::{self, ScenarioError};
use omochabox_runtime::testing::event_kind;
use omochabox_runtime::{Runtime, ValueRuntime};

/// `Runtime` を持ち、コマンドを溜めて区切り([`Host::step`]・[`Host::flush`])で当てる。
///
/// 出したコマンドをその場で当てないのは、イベントを受け取った処理(シグナル)の中でコマンドを出しても、
/// イベントの順が入り組まないようにするため。
pub struct Host<R: RuleSet, B = ValueRuntime<R>> {
    runtime: B,
    queue: VecDeque<R::Command>,
    /// 再生中の台本(ティックの昇順)
    script: VecDeque<(u64, R::Command)>,
    _rules: PhantomData<fn() -> R>,
}

impl<R: RuleSet, B: Runtime<R>> Host<R, B> {
    /// ランタイムから作る。
    pub fn with_runtime(runtime: B) -> Self {
        Self {
            runtime,
            queue: VecDeque::new(),
            script: VecDeque::new(),
            _rules: PhantomData,
        }
    }

    /// コマンドの1行(台本と同じ書式。`hop up` など)を読んで溜める。
    ///
    /// # Errors
    ///
    /// 読めない行([`RuleSet::parse_line`] と同じ)。何も溜めない。
    pub fn submit(&mut self, line: &str) -> Result<(), ParseCommandError> {
        self.push(R::parse_line(line)?);
        Ok(())
    }

    /// コマンドを型のまま溜める(Godot 側の処理も Rust で書くとき用)。
    pub fn push(&mut self, command: R::Command) {
        self.queue.push_back(command);
    }

    /// 台本を読み、これから再生する。コマンドは台本のティックに達した後の区切りで当たる
    /// (同じ区切りなら [`Host::submit`] で溜めたものより先)。
    ///
    /// # Errors
    ///
    /// 台本の誤り、または `advance` のようにステップ数が状態で決まる行([`scenario::commands`] と同じ)。
    pub fn play(&mut self, source: &str) -> Result<(), ScenarioError> {
        self.script = scenario::commands::<R>(source)?.into();
        Ok(())
    }

    /// 台本のコマンドがまだ残っているか。
    pub fn playing(&self) -> bool {
        !self.script.is_empty()
    }

    /// 溜めたコマンドを出した順に当てる(ステップは進めない)。ターン制・行動駆動のゲームはこれだけで進む。
    pub fn flush(&mut self) -> Vec<R::Event> {
        let mut events = Vec::new();
        while self
            .script
            .front()
            .is_some_and(|(tick, _)| *tick <= self.runtime.tick())
        {
            if let Some((_, command)) = self.script.pop_front() {
                events.extend(self.runtime.command(command));
            }
        }
        for command in self.queue.drain(..) {
            events.extend(self.runtime.command(command));
        }
        events
    }

    /// 溜めたコマンドを当ててから、1ステップ進める。
    pub fn step(&mut self) -> Vec<R::Event> {
        let mut events = self.flush();
        events.extend(self.runtime.step());
        events
    }

    /// 現在の状態(読み取り専用)。
    pub fn state(&self) -> &R::State {
        self.runtime.state()
    }

    /// これまでに進めたステップ数。
    pub fn tick(&self) -> u64 {
        self.runtime.tick()
    }

    /// 包んでいるランタイム(`Recorded` のログを読むときなど)。
    pub fn runtime(&self) -> &B {
        &self.runtime
    }
}

impl<R: RuleSet> Default for Host<R, ValueRuntime<R>>
where
    R::State: Default,
{
    fn default() -> Self {
        Self::with_runtime(ValueRuntime::default())
    }
}

/// イベントと状態を GDScript に渡す形にする。表示側の型に実装し、`type Rules` で対象を指す(`Narrate` と同じ形)。
///
/// 隠れ情報のあるゲームでは [`PresentAs`] も実装し、伏せた値を Godot に渡さない。
/// 数の多い個体は `Dictionary` の配列ではなく `PackedInt32Array` などにまとめる。
pub trait Present {
    /// 対象のルール集合
    type Rules: RuleSet;

    /// イベントの種類の名前。既定は `Debug` 表記の先頭の名前(`Hopped { .. }` なら `Hopped`)。
    fn kind(event: &<Self::Rules as RuleSet>::Event) -> StringName
    where
        <Self::Rules as RuleSet>::Event: Debug,
    {
        StringName::from(event_kind(event).as_str())
    }

    /// イベントの中身。
    fn event(event: &<Self::Rules as RuleSet>::Event) -> VarDictionary;

    /// 画面に要る状態。
    fn view(state: &<Self::Rules as RuleSet>::State) -> VarDictionary;
}

/// 役割から見た状態を GDScript に渡す形にする(`NarrateAs` と同じ形)。隠れ情報のあるゲームの画面はこれだけを読む。
///
/// 出来事は `Visibility::event_as` を通してから [`Present::event`] に渡す。
pub trait PresentAs: Present
where
    Self::Rules: Visibility,
{
    /// `viewer` から見た、画面に要る状態。`None` は審判(全部見える)。
    fn view_as(
        state: &<Self::Rules as RuleSet>::State,
        viewer: Option<&<Self::Rules as Visibility>::Role>,
    ) -> VarDictionary;
}

/// 結果を GDScript に返す文字列にする。成功なら空、失敗ならエラーの文言。
pub fn message<T, E: Display>(result: Result<T, E>) -> GString {
    match result {
        Ok(_) => GString::new(),
        Err(e) => GString::from(e.to_string().as_str()),
    }
}
