//! quiet: 長いログから細かい出来事を省く(`Narrate::minor`・`#!quiet`)。
//!
//! 題材は鳩時計。1ステップごとに秒針が進み(`Ticked`。細かい出来事)、12 ステップごとに鳩が鳴く(`Cuckoo`)。
//! 毎ステップのイベントをそのまま出すと、長い台本の期待ログが読めない長さになる。
//!
//! どのイベントが細かいかは、表示の側の `Narrate::minor` で決める(ルールは変えない)。
//! 台本の先頭に `#!quiet` を書くと、その台本のログ(text・brief・jsonl)から細かい出来事が省かれる。
//! `Fuzz`・`Coverage` は省かずに数える。

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod narration;
pub use narration::ENTRIES;

/// 鳩が鳴く間隔(ステップ)。
pub const EVERY: u32 = 12;

/// 状態全体。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Clock {
    /// 進んだステップ数
    pub ticks: u32,
    /// 鳴いた回数
    pub cuckoos: u32,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 秒針が進んだ(細かい出来事)
    Ticked { tick: u32 },
    /// 鳩が鳴いた
    Cuckoo { count: u32 },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Clock, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 秒針が進み、12 ごとに鳩が鳴く。
    #[rule(on_step, order = 10)]
    pub fn tick(mut state: Clock) -> Outcome {
        state.ticks += 1;
        let mut events = vec![Event::Ticked { tick: state.ticks }];
        if state.ticks.is_multiple_of(EVERY) {
            state.cuckoos += 1;
            events.push(Event::Cuckoo {
                count: state.cuckoos,
            });
        }
        Outcome { state, events }
    }
}
