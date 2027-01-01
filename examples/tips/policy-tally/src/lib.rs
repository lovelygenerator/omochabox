//! policy-tally: 遊び手を書いて、結果を数える(`Policy`・`Fixed`・`Tally`)。
//!
//! 題材はサイコロを振って合計を 21 に近づける遊び。振る(`roll`)か、やめる(`stop`)。
//! 21 を超えたら `bust`、やめたら `stop`(属性に合計)。
//!
//! 行動駆動(1コマンド = 1手)なのでステップのルールを持たない。`Fuzz::no_steps` で毎手コマンドを選ばせる。
//! 遊び手と計測は tests/tally.rs。

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

use omochabox::Rng;

/// 超えたら負けの合計。
pub const LIMIT: u32 = 21;

/// 局面。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    /// `start` を待つ
    #[default]
    Ready,
    /// 振っている
    Playing,
    /// やめた
    Stopped,
    /// 超えた
    Bust,
}

/// 状態全体。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Dice {
    /// 局面
    pub phase: Phase,
    /// 合計
    pub total: u32,
    /// 振った回数
    pub rolls: u32,
    /// 乱数
    pub rng: Rng,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 始めた
    Started,
    /// 振った
    Rolled { face: u32, total: u32 },
    /// やめた
    Stopped { total: u32 },
    /// 超えた
    Busted { total: u32 },
    /// 効かなかった
    Ignored,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Dice, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 始める(シードで乱数を決める)。
    #[rule(command)]
    pub fn start(state: Dice, seed: u64) -> Outcome {
        if state.phase != Phase::Ready {
            return Outcome::only_event(state, Event::Ignored);
        }
        let s = Dice {
            phase: Phase::Playing,
            rng: Rng::new(seed),
            ..Dice::default()
        };
        Outcome::only_event(s, Event::Started)
    }

    /// 振る。
    #[rule(command)]
    pub fn roll(mut state: Dice) -> Outcome {
        if state.phase != Phase::Playing {
            return Outcome::only_event(state, Event::Ignored);
        }
        let face = state.rng.range(1, 6) as u32;
        state.total += face;
        state.rolls += 1;
        let mut events = vec![Event::Rolled {
            face,
            total: state.total,
        }];
        if state.total > LIMIT {
            state.phase = Phase::Bust;
            events.push(Event::Busted { total: state.total });
        }
        Outcome { state, events }
    }

    /// やめる。
    #[rule(command)]
    pub fn stop(mut state: Dice) -> Outcome {
        if state.phase != Phase::Playing {
            return Outcome::only_event(state, Event::Ignored);
        }
        state.phase = Phase::Stopped;
        let total = state.total;
        Outcome::only_event(state, Event::Stopped { total })
    }

    /// 決着の結果は短い種類だけ。合計は属性に添える。
    #[rule(status)]
    pub fn status(state: &Dice) -> omochabox::Status {
        match state.phase {
            Phase::Ready | Phase::Playing => omochabox::Status::awaiting(),
            Phase::Stopped => omochabox::Status::finished("stop")
                .attr("total", i64::from(state.total))
                .attr("rolls", i64::from(state.rolls)),
            Phase::Bust => {
                omochabox::Status::finished("bust").attr("rolls", i64::from(state.rolls))
            }
        }
    }
}
