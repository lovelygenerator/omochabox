//! clock: ゲームの中の時刻で台本を書く(`#[rule(clock)]`・`step until clock`)。
//!
//! 題材はオーブンでパンを焼く。1ステップで 5 分進み、60 分で焼き上がる。
//! 途中で扉を開けてのぞく(`peek`)と、熱が逃げて 10 分よけいにかかる(時刻だけが進む)。
//!
//! `#[rule(clock)]` でゲームの中の時刻(分)を返すと:
//! - 整形ログの見出しがその時刻になる(`[分  30]`)。jsonl に `clock` が付く
//! - 台本の `step until clock T max N` で「時刻 T まで進める」と書ける
//! - 台本の `@T` は時刻ではなく外周のステップ数のまま(のぞくと、時刻とステップ数がずれる)

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod narration;
pub use narration::ENTRIES;

/// 1ステップで進む分。
pub const MINUTES_PER_STEP: u32 = 5;
/// 焼き上がりの時刻(分)。
pub const DONE: u32 = 60;
/// のぞいたときに遅れる分。
pub const PEEK_COST: u32 = 10;

/// 状態全体。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Oven {
    /// 焼いているか
    pub baking: bool,
    /// 焼き始めてからの時刻(分)
    pub minutes: u32,
    /// 焼くのに要る時間(のぞくと延びる)
    pub needed: u32,
    /// のぞいた回数
    pub peeks: u32,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 焼き始めた
    Started,
    /// のぞいた
    Peeked { needed: u32 },
    /// 焼き上がった
    Baked,
    /// 効かなかった
    Ignored,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Oven, Event>;

impl Oven {
    /// 焼き上がったか。
    pub fn done(&self) -> bool {
        self.needed > 0 && self.minutes >= self.needed
    }
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 焼き始める。
    #[rule(command)]
    pub fn bake(state: Oven) -> Outcome {
        if state.baking || state.done() {
            return Outcome::only_event(state, Event::Ignored);
        }
        let s = Oven {
            baking: true,
            needed: DONE,
            ..Oven::default()
        };
        Outcome::only_event(s, Event::Started)
    }

    /// 扉を開けてのぞく。焼き上がりが延びる。
    #[rule(command)]
    pub fn peek(mut state: Oven) -> Outcome {
        if !state.baking {
            return Outcome::only_event(state, Event::Ignored);
        }
        state.needed += PEEK_COST;
        state.peeks += 1;
        let needed = state.needed;
        Outcome::only_event(state, Event::Peeked { needed })
    }

    /// 時間が進む。
    #[rule(on_step, order = 10)]
    pub fn heat(mut state: Oven) -> Outcome {
        state.minutes += MINUTES_PER_STEP;
        if state.done() {
            state.baking = false;
            return Outcome::only_event(state, Event::Baked);
        }
        Outcome::unchanged(state)
    }

    /// 焼いている間だけ時間が進む。
    #[rule(step_when)]
    pub fn step_when(state: &Oven) -> bool {
        state.baking
    }

    /// ゲームの中の時刻(分)。ログの見出しと `step until clock` が使う。
    #[rule(clock)]
    pub fn clock(state: &Oven) -> Option<u64> {
        Some(u64::from(state.minutes))
    }

    /// 進行の状態(`step until clock` には `#[rule(status)]` も要る)。
    #[rule(status)]
    pub fn status(state: &Oven) -> omochabox::Status {
        if state.done() {
            omochabox::Status::finished("baked")
                .attr("minutes", i64::from(state.minutes))
                .attr("peeks", i64::from(state.peeks))
        } else if state.baking {
            omochabox::Status::Running
        } else {
            omochabox::Status::awaiting()
        }
    }
}
