//! starts: 途中の局面から台本を始める(`Starts`・`#!from`・`--from`)。
//!
//! 題材はすごろく。サイコロ(状態の乱数)で進み、ちょうど 20 マス目に止まればあがり。
//! 20 を超えた分は戻る。13 マス目は「ふりだしに戻る」。
//!
//! ゴールの手前の動きを確かめたいたびに、台本で最初から振り続けるのは手間。
//! 表示の型に `Starts` を実装し、名前つきの開始局面を登録すると、台本の先頭の `#!from 名前`
//! (CLI なら `--from 名前`)でその局面から始められる。局面はゲーム側の関数(`Board::near_goal`)で作る。

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

use omochabox::Rng;

pub mod narration;
pub use narration::ENTRIES;

/// あがりのマス。
pub const GOAL: u32 = 20;
/// ふりだしに戻るマス。
pub const BACK: u32 = 13;

/// 状態全体。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Board {
    /// 始めたか
    pub started: bool,
    /// いるマス
    pub at: u32,
    /// 振った回数
    pub rolls: u32,
    /// 乱数
    pub rng: Rng,
}

impl Board {
    /// `start <seed>` の直後の局面。
    pub fn new(seed: u64) -> Self {
        Board {
            started: true,
            rng: Rng::new(seed),
            ..Board::default()
        }
    }

    /// 開始局面 `near_goal`: ゴールの3マス手前(シード 1)。台本では作れない局面を、ゲーム側の関数で作る。
    pub fn near_goal() -> Self {
        Board {
            at: GOAL - 3,
            ..Board::new(9)
        }
    }
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 始めた
    Started,
    /// 進んだ
    Moved { roll: u32, to: u32 },
    /// ふりだしに戻った
    BackToStart,
    /// あがった
    Goal,
    /// 効かなかった
    Ignored,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Board, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 始める。
    #[rule(command)]
    pub fn start(state: Board, seed: u64) -> Outcome {
        if state.started {
            return Outcome::only_event(state, Event::Ignored);
        }
        Outcome::only_event(Board::new(seed), Event::Started)
    }

    /// サイコロを振って進む。
    #[rule(command)]
    pub fn roll(mut state: Board) -> Outcome {
        if !state.started || state.at == GOAL {
            return Outcome::only_event(state, Event::Ignored);
        }
        let roll = state.rng.range(1, 6) as u32;
        let ahead = state.at + roll;
        // 超えた分は戻る
        state.at = if ahead > GOAL {
            GOAL - (ahead - GOAL)
        } else {
            ahead
        };
        state.rolls += 1;
        let mut events = vec![Event::Moved { roll, to: state.at }];
        if state.at == BACK {
            state.at = 0;
            events.push(Event::BackToStart);
        } else if state.at == GOAL {
            events.push(Event::Goal);
        }
        Outcome { state, events }
    }

    /// あがったら決着。
    #[rule(status)]
    pub fn status(state: &Board) -> omochabox::Status {
        if state.at == GOAL {
            omochabox::Status::finished("goal").attr("rolls", i64::from(state.rolls))
        } else {
            omochabox::Status::awaiting()
        }
    }
}
