//! seeded-random: 乱数は「状態の一部」として持つ。
//!
//! ルールは純粋関数なので、外の乱数(時刻・OS・外部クレート)を呼ばない。
//! 代わりに、乱数の内部状態(シード)を状態に入れ、使うたびに更新して返す。
//! 同じシードから始めれば、同じコマンド列で必ず同じ結果になる(再現・リプレイ・同期対戦のため)。
//!
//! ここでは仕組みを見せるため、整数だけの小さな生成器(xorshift64)を自前で置く。
//! 自分のゲームでは、同じ考え方で作ってある `omochabox::Rng`(xoshiro256++。`Copy`・`Wire` 付き。
//! 生成する列は版をまたいで変えない)を状態に持たせればよい。

/// 乱数の内部状態。0 にしてはいけない(0 からは 0 しか出ない)ので、作るときに 0 を避ける。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Seed(u64);

impl Seed {
    /// 任意の値から作る(0 は別の値に置き換える)。
    pub fn new(value: u64) -> Self {
        Seed(if value == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            value
        })
    }

    /// 次の乱数と、更新後のシードを返す(`self` は変えない)。
    pub fn next(self) -> (u64, Seed) {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x, Seed(x))
    }

    /// `1..=sides` の出目と、更新後のシードを返す。
    pub fn roll(self, sides: u32) -> (u32, Seed) {
        let (value, next) = self.next();
        ((value % u64::from(sides)) as u32 + 1, next)
    }
}

/// サイコロ。台本から動かすときの初期状態は `Default` なので、`Default` で決まったシードを持たせる。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dice {
    /// 乱数の状態
    pub seed: Seed,
    /// 振った回数
    pub rolls: u32,
    /// 出目の合計
    pub total: u32,
}

impl Default for Dice {
    fn default() -> Self {
        Dice {
            seed: Seed::new(1),
            rolls: 0,
            total: 0,
        }
    }
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 振った
    Rolled { sides: u32, value: u32 },
    /// 面の数が足りない
    BadSides,
    /// シードを入れ替えた
    Reseeded,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Dice, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 振る。乱数は状態のシードから取り、更新したシードを状態に戻す。
    #[rule(command)]
    pub fn roll(state: Dice, sides: u32) -> Outcome {
        if sides < 2 {
            return Outcome::only_event(state, Event::BadSides);
        }
        let (value, seed) = state.seed.roll(sides);
        Outcome::only_event(
            Dice {
                seed,
                rolls: state.rolls + 1,
                total: state.total + value,
            },
            Event::Rolled { sides, value },
        )
    }

    /// シードを入れ替える。台本からシードを変える標準の方法は無いので、自作のコマンドにする。
    #[rule(command)]
    pub fn reseed(state: Dice, value: u64) -> Outcome {
        Outcome::only_event(
            Dice {
                seed: Seed::new(value),
                ..state
            },
            Event::Reseeded,
        )
    }
}
