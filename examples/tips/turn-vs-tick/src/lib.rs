//! turn-vs-tick: 「1ステップ」が何を意味するかは、ルールの書き方で決まる。
//!
//! フレームワークはステップの意味を決めない。`on_step` が毎ステップ呼ばれるだけ。
//!
//! - **ターン制**: 誰かが行動を終えるたびに `step`(1ステップ = 1ターン)。時間は「ターン数」で数える
//! - **ティック制**: 固定の間隔(例: 30Hz)で `step`(1ステップ = 1ティック)。時間は「ティック数」で数える。
//!   操作は「意図」を状態に書くだけにして、結果は `on_step` で決める
//!
//! この見本は砲台。ルールは同じで、`COOLDOWN` を何ステップと見なすかだけが違う。
//! 実時間との対応(30Hz なら 3ティック = 0.1秒)は、ルールの外(描画・ランタイムを回す側)で決める。

/// 撃ってから次に撃てるまでのステップ数。
pub const COOLDOWN: u32 = 3;

/// 砲台の状態。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Turret {
    /// 次に撃てるまでの残りステップ数(0 なら撃てる)
    pub cooldown: u32,
    /// 撃った数
    pub shots: u32,
    /// 「撃ちたい」と指示されている(ティック制の書き方で使う)
    pub trigger: bool,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 撃った
    Fired { shots: u32 },
    /// まだ撃てない
    NotReady { left: u32 },
    /// 撃てるようになった
    Ready,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Turret, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 【ターン制の書き方】コマンドがその場で結果を決める。撃てなければ `NotReady`。
    #[rule(command)]
    pub fn fire(state: Turret) -> Outcome {
        if state.cooldown > 0 {
            return Outcome::only_event(
                state,
                Event::NotReady {
                    left: state.cooldown,
                },
            );
        }
        let shots = state.shots + 1;
        Outcome::only_event(
            Turret {
                cooldown: COOLDOWN,
                shots,
                ..state
            },
            Event::Fired { shots },
        )
    }

    /// 【ティック制の書き方】コマンドは意図(引き金)を書き換えるだけ。撃つかどうかは `on_step` が決める。
    #[rule(command)]
    pub fn hold_trigger(state: Turret, on: bool) -> Outcome {
        Outcome::unchanged(Turret {
            trigger: on,
            ..state
        })
    }

    /// 毎ステップ、待ち時間を1減らす(ターン制でもティック制でも同じ)。
    #[rule(on_step, order = 1)]
    pub fn cool_down(state: Turret) -> Outcome {
        match state.cooldown {
            0 => Outcome::unchanged(state),
            1 => Outcome::only_event(
                Turret {
                    cooldown: 0,
                    ..state
                },
                Event::Ready,
            ),
            n => Outcome::unchanged(Turret {
                cooldown: n - 1,
                ..state
            }),
        }
    }

    /// 毎ステップ、引き金が引かれていて撃てるなら撃つ(ティック制の書き方)。`cool_down` のあとに実行する。
    #[rule(on_step, order = 2)]
    pub fn auto_fire(state: Turret) -> Outcome {
        if !state.trigger || state.cooldown > 0 {
            return Outcome::unchanged(state);
        }
        let shots = state.shots + 1;
        Outcome::only_event(
            Turret {
                cooldown: COOLDOWN,
                shots,
                ..state
            },
            Event::Fired { shots },
        )
    }
}
