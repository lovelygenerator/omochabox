//! replay-snapshot: コマンド列の記録と再生、状態の写し(スナップショット)からの再開。
//!
//! ルールは決定論なので、**コマンド列を保存すれば全イベント・全状態を再現できる**(イベントは使い捨て)。
//! 長い試合は「写し + その後のコマンド列」で途中から再開できる(巻き戻し・途中参加・不具合の再現)。

use omochabox::wire::{Reader, Wire, WireError, Writer};

/// 得点板。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Tally {
    /// 得点
    pub score: u32,
    /// 毎ステップ入る点
    pub bonus: u32,
}

// 写しを1行の文字列にして保存・送信したいときは `Wire` を実装する(数値・bool・String・Option・Vec・2要素の組が使える)。
impl Wire for Tally {
    fn encode(&self, w: &mut Writer) {
        self.score.encode(w);
        self.bonus.encode(w);
    }

    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Tally {
            score: u32::decode(r)?,
            bonus: u32::decode(r)?,
        })
    }
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 点が入った
    Scored { amount: u32 },
    /// 毎ステップの点が変わった
    BonusSet { bonus: u32 },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Tally, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 点を足す。
    #[rule(command)]
    pub fn add(state: Tally, amount: u32) -> Outcome {
        Outcome::only_event(
            Tally {
                score: state.score + amount,
                ..state
            },
            Event::Scored { amount },
        )
    }

    /// 毎ステップ入る点を決める。
    #[rule(command)]
    pub fn set_bonus(state: Tally, bonus: u32) -> Outcome {
        Outcome::only_event(Tally { bonus, ..state }, Event::BonusSet { bonus })
    }

    /// 毎ステップ、ボーナスが入る。
    #[rule(on_step, order = 1)]
    pub fn accrue(state: Tally) -> Outcome {
        if state.bonus == 0 {
            return Outcome::unchanged(state);
        }
        Outcome::only_event(
            Tally {
                score: state.score + state.bonus,
                ..state
            },
            Event::Scored {
                amount: state.bonus,
            },
        )
    }
}
