//! status: 入力待ち・決着を外周に伝える(`#[rule(status)]`)。
//!
//! 題材は、燃えるろうそくを吹き消すだけの遊び。火をつける(`light`)と時間が進み、
//! 全部を吹き消せば `clear`、1本でも燃え尽きれば `burned`。
//!
//! `#[rule(status)]` を宣言すると、外周がゲームの進み具合を知る:
//! - 台本の `advance` / `step until finished max N` が使える(宣言しないと台本の読み込みでエラー)
//! - `Fuzz::stop_on_finished`・`FuzzRun::result()`・`Coverage::assert_results`・`Tally` が結果を数える
//! - 整形ログに `■ finished: clear (ticks=4)` が出る
//!
//! 結果のラベルは短い種類だけにし、数は属性(`attr`)に添える。

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod narration;
pub use narration::ENTRIES;

/// 1本のろうそくが燃え尽きるまでのステップ数。
pub const BURN: u32 = 5;

/// 局面。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    /// 火をつける前(入力を待つ)
    #[default]
    Ready,
    /// 燃えている(時間が進む)
    Burning,
    /// 全部吹き消した
    Clear,
    /// 燃え尽きた
    Burned,
}

/// 状態全体。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Candles {
    /// 局面
    pub phase: Phase,
    /// 燃えている本数
    pub lit: u32,
    /// 吹き消した本数
    pub blown: u32,
    /// 火をつけてからのステップ数
    pub ticks: u32,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 火をつけた
    Lit { count: u32 },
    /// 1本吹き消した
    Blown { left: u32 },
    /// 全部吹き消した
    Cleared,
    /// 燃え尽きた
    BurnedOut,
    /// 効かなかった
    Ignored,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Candles, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 火をつける。
    #[rule(command)]
    pub fn light(state: Candles, count: u32) -> Outcome {
        if state.phase != Phase::Ready || count == 0 {
            return Outcome::only_event(state, Event::Ignored);
        }
        let s = Candles {
            phase: Phase::Burning,
            lit: count,
            ..Candles::default()
        };
        Outcome::only_event(s, Event::Lit { count })
    }

    /// 1本吹き消す。
    #[rule(command)]
    pub fn blow(mut state: Candles) -> Outcome {
        if state.phase != Phase::Burning {
            return Outcome::only_event(state, Event::Ignored);
        }
        state.lit -= 1;
        state.blown += 1;
        let mut events = vec![Event::Blown { left: state.lit }];
        if state.lit == 0 {
            state.phase = Phase::Clear;
            events.push(Event::Cleared);
        }
        Outcome { state, events }
    }

    /// 時間が進む。燃え尽きたら決着。
    #[rule(on_step, order = 10)]
    pub fn burn(mut state: Candles) -> Outcome {
        state.ticks += 1;
        if state.ticks >= BURN {
            state.phase = Phase::Burned;
            return Outcome::only_event(state, Event::BurnedOut);
        }
        Outcome::unchanged(state)
    }

    /// 燃えている間だけ時間が進む。
    #[rule(step_when)]
    pub fn step_when(state: &Candles) -> bool {
        state.phase == Phase::Burning
    }

    /// 進行の状態: 火をつける前は入力待ち、燃えている間は進行中、終われば決着。
    #[rule(status)]
    pub fn status(state: &Candles) -> omochabox::Status {
        match state.phase {
            Phase::Ready => omochabox::Status::awaiting(),
            Phase::Burning => omochabox::Status::Running,
            Phase::Clear => omochabox::Status::finished("clear")
                .attr("ticks", i64::from(state.ticks))
                .attr("blown", i64::from(state.blown)),
            Phase::Burned => omochabox::Status::finished("burned")
                .attr("blown", i64::from(state.blown))
                .attr("left", i64::from(state.lit)),
        }
    }
}
