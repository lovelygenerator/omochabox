//! narrate: 表示文言(`Narrate`)はルールの外に書く。ルールは「何が起きたか」だけを返す。
//!
//! - `Narrate` は**表示側の型**に実装し、`type Rules` で対象のルール集合を指す
//!   (ルール集合の型は別のクレートにあるので、そちらには直接実装できない)
//! - 文言を書く前は `DebugText<Rules>` を登録すれば `Debug` 表記で動く
//! - ログは人が読む `Text` と、機械が読む `JsonLines` の2形式で出せる(同じ実行から)

#![forbid(unsafe_code)]

pub mod narration;

pub use narration::ENTRIES;

/// ランプの状態。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Lamp {
    /// 点いているか
    pub on: bool,
    /// 明るさ(0〜5)
    pub level: u8,
}

/// 起きたこと。表示の文言は含めない。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 点いた
    TurnedOn,
    /// 消えた
    TurnedOff,
    /// 明るさが変わった
    Dimmed { level: u8 },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Lamp, Event>;

/// 明るさの最大。
pub const MAX_LEVEL: u8 = 5;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 点ける(明るさ1から)。
    #[rule(command)]
    pub fn switch_on(state: Lamp) -> Outcome {
        if state.on {
            return Outcome::unchanged(state);
        }
        Outcome::only_event(Lamp { on: true, level: 1 }, Event::TurnedOn)
    }

    /// 消す。
    #[rule(command)]
    pub fn switch_off(state: Lamp) -> Outcome {
        if !state.on {
            return Outcome::unchanged(state);
        }
        Outcome::only_event(Lamp::default(), Event::TurnedOff)
    }

    /// 明るさを変える(点いているときだけ。範囲に丸める)。
    #[rule(command)]
    pub fn dim(state: Lamp, level: u8) -> Outcome {
        if !state.on {
            return Outcome::unchanged(state);
        }
        let level = level.clamp(1, MAX_LEVEL);
        Outcome::only_event(Lamp { level, ..state }, Event::Dimmed { level })
    }
}
