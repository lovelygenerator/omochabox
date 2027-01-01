//! ルールを実行する部分(ランタイム)。ここをアダプタとして差し替えられるようにする。
//!
//! 外周(シナリオ実行・CLI・描画)は `Runtime` トレイトだけを使う。
//! ルール(`RuleSet`)も外周も、状態がどこにどう保存されているかを知らない。
//!
//! いまある実装:
//!   - `ValueRuntime` : 状態を1つの値としてそのまま持つ(標準)
//!   - `Recorded`     : 別のランタイムを包み、与えたコマンドをティックつきで記録する(リプレイ用)
//!
//! 状態の正本は常にランタイムが値で持つ。ECS・エンジン(例: Bevy)へのブリッジは別クレートに置き、
//! ランタイムを包んで、状態とイベントから ECS 側へ表示用の写し(射影)を作る。
//! ECS 側から状態を直接書き換えない(変更の入口はコマンドだけ。決定論とリプレイのため)。
//! そのため `state()` は参照を返せばよい。参照を返せないランタイムが現れたら、
//! 戻り値を関連型(`Deref<Target = State>`)に変える。

use crate::sync::Snapshot;
use omochabox::RuleSet;

/// ルールの実行と状態の保存を担うアダプタ。
pub trait Runtime<R: RuleSet> {
    /// コマンドを適用する。
    fn command(&mut self, command: R::Command) -> Vec<R::Event>;
    /// 1ステップ(ターン制なら1ターン、リアルタイムなら1ティック)進める。
    fn step(&mut self) -> Vec<R::Event>;
    /// これまでに進めたステップ数。
    fn tick(&self) -> u64;
    /// 現在の状態(読み取り専用)。
    fn state(&self) -> &R::State;
}

/// 状態を1つの値として持つランタイム。
pub struct ValueRuntime<R: RuleSet> {
    state: Option<R::State>,
    tick: u64,
}

impl<R: RuleSet> ValueRuntime<R> {
    /// 状態から作る。ステップ数は 0 から始まる
    pub fn from_state(state: R::State) -> Self {
        Self {
            state: Some(state),
            tick: 0,
        }
    }

    /// 現在の状態とティックの写しを取る。
    pub fn snapshot(&self) -> Snapshot<R::State>
    where
        R::State: Clone,
    {
        Snapshot {
            tick: self.tick,
            state: self.state().clone(),
        }
    }

    /// 写しの時点から再開する(巻き戻し・途中参加)。
    pub fn from_snapshot(snapshot: Snapshot<R::State>) -> Self {
        Self {
            state: Some(snapshot.state),
            tick: snapshot.tick,
        }
    }

    fn apply(
        &mut self,
        rule: impl FnOnce(R::State) -> omochabox::Outcome<R::State, R::Event>,
    ) -> Vec<R::Event> {
        let out = rule(self.state.take().expect("状態は常にある"));
        self.state = Some(out.state);
        out.events
    }
}

impl<R: RuleSet> Default for ValueRuntime<R>
where
    R::State: Default,
{
    fn default() -> Self {
        Self::from_state(R::State::default())
    }
}

impl<R: RuleSet> Runtime<R> for ValueRuntime<R> {
    fn command(&mut self, command: R::Command) -> Vec<R::Event> {
        self.apply(|s| R::handle(s, command))
    }

    fn step(&mut self) -> Vec<R::Event> {
        let events = self.apply(R::step);
        self.tick += 1;
        events
    }

    fn tick(&self) -> u64 {
        self.tick
    }

    fn state(&self) -> &R::State {
        self.state.as_ref().expect("状態は常にある")
    }
}

/// 別のランタイムを包み、コマンドを「何ステップ目に与えたか」と一緒に記録する。
/// ルールは決定論なので、この記録だけで同じ結果を再現できる(リプレイ・不具合の再現・同期対戦)。
pub struct Recorded<R: RuleSet, B> {
    inner: B,
    log: Vec<(u64, R::Command)>,
}

impl<R: RuleSet, B: Runtime<R>> Recorded<R, B> {
    /// `inner` を包む。記録は空から始まる
    pub fn new(inner: B) -> Self {
        Self {
            inner,
            log: Vec::new(),
        }
    }

    /// これまでに与えたコマンドを、与えた時点のステップ数つきで返す
    pub fn log(&self) -> &[(u64, R::Command)] {
        &self.log
    }
}

impl<R: RuleSet, B: Runtime<R>> Runtime<R> for Recorded<R, B> {
    fn command(&mut self, command: R::Command) -> Vec<R::Event> {
        self.log.push((self.inner.tick(), command.clone()));
        self.inner.command(command)
    }

    fn step(&mut self) -> Vec<R::Event> {
        self.inner.step()
    }

    fn tick(&self) -> u64 {
        self.inner.tick()
    }

    fn state(&self) -> &R::State {
        self.inner.state()
    }
}

/// 記録したコマンド列を、別のランタイムで `until` ステップ目まで再生する。
pub fn replay<R: RuleSet, B: Runtime<R>>(
    log: &[(u64, R::Command)],
    mut runtime: B,
    until: u64,
) -> B {
    // 途中のティックから再開するランタイムでは、それより前のコマンドは適用済みとして飛ばす。
    let mut next = log.partition_point(|(tick, _)| *tick < runtime.tick());
    loop {
        while let Some((tick, command)) = log.get(next) {
            if *tick > runtime.tick() {
                break;
            }
            runtime.command(command.clone());
            next += 1;
        }
        if runtime.tick() >= until {
            return runtime;
        }
        runtime.step();
    }
}
