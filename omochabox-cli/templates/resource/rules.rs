//! {{name}}: 資源(`cargo omochabox pattern apply resource` で生成。生成した後は自由に書き換えてよい)。
//!
//! ルール:
//! - 量は 0 以上、`MAX` 以下にとどまる。始めは `START`
//! - `gain n` で増やす。`MAX` を超えた分は捨て、捨てた量を `Gained` に添える
//! - `spend n` は足りるときだけ払う。足りなければ状態を変えず `Ignored` で返す

/// 持てる量の最大。
pub const MAX: u32 = {{max}};
/// 始めの量。
pub const START: u32 = {{start}};

/// 状態。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct State {
    /// 持っている量
    pub amount: u32,
}

impl Default for State {
    fn default() -> Self {
        Self { amount: START }
    }
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 増えた
    Gained {
        /// 増えた量
        amount: u32,
        /// 上限を超えて捨てた量
        wasted: u32,
    },
    /// 払った
    Spent {
        /// 払った量
        amount: u32,
    },
    /// 足りなくて払えなかった(状態は変わらない)
    Ignored {
        /// 要る量
        need: u32,
        /// 持っている量
        have: u32,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<State, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 増やす。
    #[rule(command)]
    pub fn gain(state: State, amount: u32) -> Outcome {
        let room = MAX - state.amount;
        let got = amount.min(room);
        Outcome::only_event(
            State {
                amount: state.amount + got,
            },
            Event::Gained {
                amount: got,
                wasted: amount - got,
            },
        )
    }

    /// 払う。
    #[rule(command)]
    pub fn spend(state: State, amount: u32) -> Outcome {
        if amount > state.amount {
            return Outcome::only_event(
                state,
                Event::Ignored {
                    need: amount,
                    have: state.amount,
                },
            );
        }
        Outcome::only_event(
            State {
                amount: state.amount - amount,
            },
            Event::Spent { amount },
        )
    }
}
