//! scenario-test: 台本(`.scn`)と期待ログ(`.expected.txt`)で、ルールの挙動を丸ごと確かめる。
//!
//! 台本を実行したログを、保存してある期待ログと比べる(スナップショットテスト)。
//! ルールを変えて挙動が変わったら、ログの差分としてテストが落ちる。意図した変更なら
//! `BLESS=1 cargo test -p tip-scenario-test` で期待ログを作り直し、差分を目で見てからコミットする。

#![forbid(unsafe_code)]

pub mod narration;

pub use narration::ENTRIES;

/// 1個の値段。
pub const PRICE: u32 = 3;

/// 自動販売機の状態。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Machine {
    /// 入れたお金(まだ使っていない分)
    pub credit: u32,
    /// 在庫
    pub stock: u32,
    /// 売れた数
    pub sold: u32,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// お金を入れた(入れたあとの合計)
    Credited { total: u32 },
    /// 売れた(おつり)
    Sold { change: u32 },
    /// お金が足りない
    NeedMore { short: u32 },
    /// 売り切れ
    SoldOut,
    /// 補充した
    Refilled { stock: u32 },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Machine, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// お金を入れる。
    #[rule(command)]
    pub fn coin(state: Machine, value: u32) -> Outcome {
        let total = state.credit + value;
        Outcome::only_event(
            Machine {
                credit: total,
                ..state
            },
            Event::Credited { total },
        )
    }

    /// ボタンを押す。
    #[rule(command)]
    pub fn push(state: Machine) -> Outcome {
        if state.stock == 0 {
            return Outcome::only_event(state, Event::SoldOut);
        }
        if state.credit < PRICE {
            return Outcome::only_event(
                state,
                Event::NeedMore {
                    short: PRICE - state.credit,
                },
            );
        }
        Outcome::only_event(
            Machine {
                credit: 0,
                stock: state.stock - 1,
                sold: state.sold + 1,
            },
            Event::Sold {
                change: state.credit - PRICE,
            },
        )
    }

    /// 補充する。
    #[rule(command)]
    pub fn refill(state: Machine, count: u32) -> Outcome {
        let stock = state.stock + count;
        Outcome::only_event(Machine { stock, ..state }, Event::Refilled { stock })
    }
}
