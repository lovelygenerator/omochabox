//! omochabox のルールを Bevy の中で動かすブリッジ。
//!
//! 考え方: **状態の正本は `Runtime` が値で持ち、ECS は表示用の写し(射影)**。
//! ECS 側から状態を書き換えず、変更は [`SubmitCommand`] だけで行う(決定論とリプレイを守るため)。
//!
//! - [`Sim`]            : `Runtime` を持つ `Resource`。状態は `Sim::state()` で読む
//! - [`SubmitCommand`]  : コマンドを出す `Message`。次の更新でまとめて適用される
//! - [`RuleEvent`]      : ルールが返したドメインイベントを流す `Message`
//! - [`OmochaboxPlugin`]: 上のものを登録し、`FixedUpdate`(既定)で「コマンド適用 → 1ステップ」を回す
//! - [`Project`]        : 状態とイベントから、エンティティ・コンポーネントを作る/更新する/消す(利用者が書く)
//!
//! # 使い方
//! ```ignore
//! App::new()
//!     .add_plugins(Omochabox::<Rules>::default())             // 既定: ValueRuntime を初期状態から
//!     .add_plugins(ProjectPlugin::<Rules, MyProjection>::new(MyProjection::default()))
//!     .add_systems(Update, |mut out: MessageWriter<SubmitCommand<Rules>>| {
//!         out.write(SubmitCommand::new(Command::Spawn { .. }));
//!     });
//! ```
//! 固定ティックの周期は Bevy の `Time<Fixed>`(既定 64Hz)で決まる。`Time::<Fixed>::from_hz(30.0)` で変える。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::intern::Interned;
use bevy_ecs::message::{Message, MessageReader, MessageWriter};
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::ScheduleLabel;
use omochabox::RuleSet;
use omochabox_runtime::{Runtime, ValueRuntime};
use std::marker::PhantomData;
use std::sync::Mutex;

/// ブリッジが扱える `RuleSet` の条件(Bevy の `Resource` / `Message` は `Send + Sync` を求める)。
pub trait BevyRules: RuleSet + Send + Sync + 'static
where
    Self::State: Send + Sync,
    Self::Command: Send + Sync,
    Self::Event: Send + Sync,
{
}

impl<R> BevyRules for R
where
    R: RuleSet + Send + Sync + 'static,
    R::State: Send + Sync,
    R::Command: Send + Sync,
    R::Event: Send + Sync,
{
}

/// `Runtime` を持つ `Resource`。状態の正本はここにあり、ECS は読むだけ。
#[derive(Resource)]
pub struct Sim<R: RuleSet, B = ValueRuntime<R>> {
    runtime: B,
    _rules: PhantomData<fn() -> R>,
}

impl<R: RuleSet, B: Runtime<R>> Sim<R, B> {
    /// ランタイムから作る
    pub fn new(runtime: B) -> Self {
        Self {
            runtime,
            _rules: PhantomData,
        }
    }

    /// 現在の状態(読み取り専用)
    pub fn state(&self) -> &R::State {
        self.runtime.state()
    }

    /// これまでに進めたステップ数
    pub fn tick(&self) -> u64 {
        self.runtime.tick()
    }

    /// 包んでいるランタイム(`Recorded` のログを読むときなど)
    pub fn runtime(&self) -> &B {
        &self.runtime
    }
}

/// コマンドを出す `Message`。次に [`OmochaboxPlugin`] のシステムが動くとき、出した順に適用される。
#[derive(Message)]
pub struct SubmitCommand<R: RuleSet>(pub R::Command, PhantomData<fn() -> R>)
where
    R::Command: Send + Sync + 'static;

impl<R: RuleSet> SubmitCommand<R>
where
    R::Command: Send + Sync + 'static,
{
    /// コマンドを包む
    pub fn new(command: R::Command) -> Self {
        Self(command, PhantomData)
    }
}

/// ルールが返したドメインイベントを流す `Message`。表示・効果音などはこれを読んで行う。
#[derive(Message)]
pub struct RuleEvent<R: RuleSet>(pub R::Event, PhantomData<fn() -> R>)
where
    R::Event: Send + Sync + 'static;

impl<R: RuleSet> RuleEvent<R>
where
    R::Event: Send + Sync + 'static,
{
    /// イベントを包む
    pub fn new(event: R::Event) -> Self {
        Self(event, PhantomData)
    }
}

/// ルールを Bevy で動かすプラグイン。`Sim` を登録し、毎回「出されたコマンドを適用 → 1ステップ進める」。
pub struct OmochaboxPlugin<R: RuleSet, B = ValueRuntime<R>> {
    runtime: Mutex<Option<B>>,
    schedule: Interned<dyn ScheduleLabel>,
    _rules: PhantomData<fn() -> R>,
}

/// 既定のランタイム(`ValueRuntime`)を初期状態から始めるプラグイン。
pub type OmochaboxDefault<R> = OmochaboxPlugin<R, ValueRuntime<R>>;

impl<R: RuleSet, B> OmochaboxPlugin<R, B> {
    /// 使うランタイムを渡して作る。システムは `FixedUpdate` に入る。
    pub fn with_runtime(runtime: B) -> Self {
        Self {
            runtime: Mutex::new(Some(runtime)),
            schedule: FixedUpdate.intern(),
            _rules: PhantomData,
        }
    }

    /// システムを入れるスケジュールを変える(既定は `FixedUpdate`。テストでは `Update` が便利)。
    pub fn in_schedule(mut self, schedule: impl ScheduleLabel) -> Self {
        self.schedule = schedule.intern();
        self
    }
}

impl<R: RuleSet> OmochaboxPlugin<R, ValueRuntime<R>> {
    /// 状態から始める(`ValueRuntime`)。
    pub fn from_state(state: R::State) -> Self {
        Self::with_runtime(ValueRuntime::from_state(state))
    }
}

impl<R: RuleSet> Default for OmochaboxPlugin<R, ValueRuntime<R>>
where
    R::State: Default,
{
    fn default() -> Self {
        Self::from_state(R::State::default())
    }
}

impl<R, B> Plugin for OmochaboxPlugin<R, B>
where
    R: BevyRules,
    R::State: Send + Sync,
    R::Command: Send + Sync,
    R::Event: Send + Sync,
    B: Runtime<R> + Send + Sync + 'static,
{
    fn build(&self, app: &mut App) {
        let runtime = self
            .runtime
            .lock()
            .expect("プラグインのロック")
            .take()
            .expect("プラグインは1回だけ追加できる");
        app.insert_resource(Sim::<R, B>::new(runtime))
            .add_message::<SubmitCommand<R>>()
            .add_message::<RuleEvent<R>>()
            .add_systems(self.schedule, run_sim::<R, B>);
    }
}

/// 出されたコマンドを適用し、1ステップ進める。イベントは起きた順に `RuleEvent` として流す。
fn run_sim<R, B>(
    mut sim: ResMut<Sim<R, B>>,
    mut commands: MessageReader<SubmitCommand<R>>,
    mut events: MessageWriter<RuleEvent<R>>,
) where
    R: BevyRules,
    R::State: Send + Sync,
    R::Command: Send + Sync,
    R::Event: Send + Sync,
    B: Runtime<R> + Send + Sync + 'static,
{
    for SubmitCommand(command, _) in commands.read() {
        for event in sim.runtime.command(command.clone()) {
            events.write(RuleEvent::new(event));
        }
    }
    for event in sim.runtime.step() {
        events.write(RuleEvent::new(event));
    }
}

/// 状態とイベントから、ECS 側の写し(エンティティ・コンポーネント)を作る/更新する/消す。利用者が書く。
///
/// `update` は [`ProjectPlugin`] が **ステップごとに1回**、そのステップで起きたイベントと一緒に呼ぶ。
/// ここから状態を書き換えることはできない(`&R::State` を渡すだけ)。
pub trait Project<R: RuleSet>: Send + Sync + 'static {
    /// 写しを更新する。`commands` でエンティティ・コンポーネントを足す/変える/消す。
    fn update(&mut self, commands: &mut Commands, state: &R::State, events: &[&R::Event]);
}

/// [`Project`] を登録するプラグイン。`OmochaboxPlugin` が動いた後に写しを更新する。
pub struct ProjectPlugin<R: RuleSet, P, B = ValueRuntime<R>> {
    projector: Mutex<Option<P>>,
    schedule: Interned<dyn ScheduleLabel>,
    _rules: PhantomData<fn() -> (R, B)>,
}

impl<R: RuleSet, P, B> ProjectPlugin<R, P, B> {
    /// 写しを作る処理を渡して作る。`OmochaboxPlugin` と同じスケジュール(`FixedUpdate`)に入る。
    pub fn new(projector: P) -> Self {
        Self {
            projector: Mutex::new(Some(projector)),
            schedule: FixedUpdate.intern(),
            _rules: PhantomData,
        }
    }

    /// `OmochaboxPlugin::in_schedule` と同じスケジュールを指定する。
    pub fn in_schedule(mut self, schedule: impl ScheduleLabel) -> Self {
        self.schedule = schedule.intern();
        self
    }
}

#[derive(Resource)]
struct Projector<R: RuleSet, P>(P, PhantomData<fn() -> R>);

impl<R, P, B> Plugin for ProjectPlugin<R, P, B>
where
    R: BevyRules,
    R::State: Send + Sync,
    R::Command: Send + Sync,
    R::Event: Send + Sync,
    P: Project<R>,
    B: Runtime<R> + Send + Sync + 'static,
{
    fn build(&self, app: &mut App) {
        let projector = self
            .projector
            .lock()
            .expect("プラグインのロック")
            .take()
            .expect("プラグインは1回だけ追加できる");
        app.insert_resource(Projector::<R, P>(projector, PhantomData))
            .add_systems(self.schedule, project::<R, P, B>.after(run_sim::<R, B>));
    }
}

fn project<R, P, B>(
    sim: Res<Sim<R, B>>,
    mut projector: ResMut<Projector<R, P>>,
    mut events: MessageReader<RuleEvent<R>>,
    mut commands: Commands,
) where
    R: BevyRules,
    R::State: Send + Sync,
    R::Command: Send + Sync,
    R::Event: Send + Sync,
    P: Project<R>,
    B: Runtime<R> + Send + Sync + 'static,
{
    let events: Vec<&R::Event> = events.read().map(|e| &e.0).collect();
    projector.0.update(&mut commands, sim.state(), &events);
}
