//! {{name}}: 待ち時間(`cargo omochabox pattern apply cooldown` で生成。生成した後は自由に書き換えてよい)。
//!
//! ルール:
//! - 待ち時間が 0 のときだけ `use` できる。使うと待ち時間は `COOLDOWN` になる
//! - 待ち時間が残っているときの `use` は状態を変えず、残りを添えて `Ignored` で返す
//! - ステップごとに待ち時間は 1 減り、0 になったら `Ready` を出す

/// 使った後に使えないステップ数。
pub const COOLDOWN: u32 = {{cooldown}};

/// 状態。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct State {
    /// 次に使えるまでの残りのステップ数(0 なら使える)
    pub cooldown: u32,
    /// これまでに使った回数
    pub used: u32,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 使った
    Used,
    /// また使えるようになった
    Ready,
    /// 待ち時間が残っていて使えなかった(状態は変わらない)
    Ignored {
        /// 残りのステップ数
        remaining: u32,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<State, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 使う。
    #[rule(command, name = "use")]
    pub fn activate(state: State) -> Outcome {
        if state.cooldown > 0 {
            return Outcome::only_event(
                state,
                Event::Ignored {
                    remaining: state.cooldown,
                },
            );
        }
        Outcome::only_event(
            State {
                cooldown: COOLDOWN,
                used: state.used + 1,
            },
            Event::Used,
        )
    }

    /// 待ち時間を 1 減らす。
    #[rule(on_step, order = 10)]
    pub fn count_down(state: State) -> Outcome {
        match state.cooldown {
            0 => Outcome::unchanged(state),
            1 => Outcome::only_event(
                State {
                    cooldown: 0,
                    ..state
                },
                Event::Ready,
            ),
            n => Outcome::unchanged(State {
                cooldown: n - 1,
                ..state
            }),
        }
    }
}
