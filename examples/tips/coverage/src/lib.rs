//! coverage: 全コマンド・全理由・全結果が、どこかで一度は出たかを確かめる(`Coverage`)。
//!
//! 題材は暗証番号の金庫。番号を入れ(`enter`)、合えば開く。3回まちがえると締め出される。
//! 台本の局面づくりのために、番号を決める仕込みのコマンド(`set_code`。`staging`)を持つ。
//!
//! `Coverage` は、複数の `Fuzz` の結果・台本の実行・手書きのテストのイベントを足し合わせて、
//! - 仕込みを除く全コマンドが使われたか(`assert_all_commands`)
//! - ラベル(`Ignored` の理由など)が出たか(`assert_labels_each` / `assert_labels`)
//! - 決着の結果が出たか(`assert_results`)
//!
//! を確かめる。網羅のテストは1本(tests/coverage.rs)にまとめる。

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod narration;
pub use narration::ENTRIES;

/// まちがえてよい回数。
pub const TRIES: u8 = 3;

/// 局面。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    /// 閉まっている
    #[default]
    Locked,
    /// 開いた
    Open,
    /// 締め出された
    LockedOut,
}

/// 状態全体。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Safe {
    /// 局面
    pub phase: Phase,
    /// 正しい番号(0〜9999)
    pub code: u32,
    /// 残りの回数
    pub misses: u8,
}

/// 受け付けなかった理由。`derive(Arg)` にすると `Reason::ALL` で全部の理由を並べられる。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Reason {
    /// 開いた・締め出された後
    Finished,
    /// 4桁より大きい番号
    TooLong,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 番号を決めた(仕込み)
    CodeSet,
    /// 開いた
    Opened,
    /// まちがえた
    Wrong { left: u8 },
    /// 締め出された
    LockedOut,
    /// 受け付けなかった
    Ignored { reason: Reason },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Safe, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 番号を入れる。
    #[rule(command)]
    pub fn enter(mut state: Safe, code: u32) -> Outcome {
        if state.phase != Phase::Locked {
            return Outcome::only_event(
                state,
                Event::Ignored {
                    reason: Reason::Finished,
                },
            );
        }
        if code > 9999 {
            return Outcome::only_event(
                state,
                Event::Ignored {
                    reason: Reason::TooLong,
                },
            );
        }
        if code == state.code {
            state.phase = Phase::Open;
            return Outcome::only_event(state, Event::Opened);
        }
        state.misses += 1;
        let left = TRIES - state.misses;
        let mut events = vec![Event::Wrong { left }];
        if left == 0 {
            state.phase = Phase::LockedOut;
            events.push(Event::LockedOut);
        }
        Outcome { state, events }
    }

    /// 番号を決める(台本・テストの局面づくり用。網羅の検査から外れる)。
    #[rule(command, staging)]
    pub fn set_code(mut state: Safe, code: u32) -> Outcome {
        state.code = code;
        Outcome::only_event(state, Event::CodeSet)
    }

    /// 開くか締め出されたら決着。
    #[rule(status)]
    pub fn status(state: &Safe) -> omochabox::Status {
        match state.phase {
            Phase::Locked => omochabox::Status::awaiting(),
            Phase::Open => {
                omochabox::Status::finished("opened").attr("misses", i64::from(state.misses))
            }
            Phase::LockedOut => omochabox::Status::finished("locked_out"),
        }
    }
}
