//! fuzz: 不変条件(= 仕様)を書いて、固定シードのランダムな操作列で確かめる。
//!
//! 銀行の口座。口座 A から B へ送金すると手数料を取る。どんな操作列でも「お金は増えも消えもしない」
//! (預けた額 = A + B + 手数料の累計 + 引き出した額)が守られることを `Fuzz` で確かめる。
//! `buggy_rules` は手数料を取りこぼす(お金が消える)バグ入りの版で、`Fuzz` が見つけることを確かめるためのもの。

/// 送金の手数料。
pub const FEE: u32 = 1;

/// 口座。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bank {
    /// 口座 A の残高
    pub a: u32,
    /// 口座 B の残高
    pub b: u32,
    /// 受け取った手数料の累計
    pub fees: u32,
    /// 預けた額の累計
    pub deposited: u32,
    /// 引き出した額の累計
    pub withdrawn: u32,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// A に預けた
    Deposited { amount: u32 },
    /// A から B へ送った
    Transferred { amount: u32 },
    /// B から引き出した
    Withdrew { amount: u32 },
    /// 残高が足りない
    Insufficient,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Bank, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// A に預ける。
    #[rule(command)]
    pub fn deposit(state: Bank, amount: u32) -> Outcome {
        Outcome::only_event(
            Bank {
                a: state.a + amount,
                deposited: state.deposited + amount,
                ..state
            },
            Event::Deposited { amount },
        )
    }

    /// A から B へ送る(手数料つき)。
    #[rule(command)]
    pub fn transfer(state: Bank, amount: u32) -> Outcome {
        if state.a < amount + FEE {
            return Outcome::only_event(state, Event::Insufficient);
        }
        Outcome::only_event(
            Bank {
                a: state.a - amount - FEE,
                b: state.b + amount,
                fees: state.fees + FEE,
                ..state
            },
            Event::Transferred { amount },
        )
    }

    /// B から引き出す。
    #[rule(command)]
    pub fn withdraw(state: Bank, amount: u32) -> Outcome {
        if state.b < amount {
            return Outcome::only_event(state, Event::Insufficient);
        }
        Outcome::only_event(
            Bank {
                b: state.b - amount,
                withdrawn: state.withdrawn + amount,
                ..state
            },
            Event::Withdrew { amount },
        )
    }
}

/// バグ入りの版(テスト用)。送金で手数料を引くのに、手数料の累計に足し忘れている。
#[omochabox::rules]
pub mod buggy_rules {
    use super::*;

    /// A に預ける。
    #[rule(command)]
    pub fn deposit(state: Bank, amount: u32) -> Outcome {
        Outcome::only_event(
            Bank {
                a: state.a + amount,
                deposited: state.deposited + amount,
                ..state
            },
            Event::Deposited { amount },
        )
    }

    /// A から B へ送る。バグ: 手数料を A から引くが、`fees` に足していない。
    #[rule(command)]
    pub fn transfer(state: Bank, amount: u32) -> Outcome {
        if state.a < amount + FEE {
            return Outcome::only_event(state, Event::Insufficient);
        }
        Outcome::only_event(
            Bank {
                a: state.a - amount - FEE,
                b: state.b + amount,
                ..state
            },
            Event::Transferred { amount },
        )
    }
}
