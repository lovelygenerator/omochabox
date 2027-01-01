//! 進行の状態(`RuleSet::status`。`#[rule(status)]` で宣言する)を使う外周の補助。
//!
//! 入力待ちか決着まで `step` を進める `advance`。
//! 台本の `advance`、多数のシードを流す集計の土台になる。

use std::fmt;

use omochabox::{RuleSet, Status};

use crate::runtime::Runtime;

/// `advance` の既定の上限ステップ数。決着も入力待ちも来ない(無限に進む)ルールを見つけるための安全網。
pub const ADVANCE_LIMIT: u64 = 100_000;

/// 上限まで進めても、入力待ちにも決着にもならなかった。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AdvanceLimit {
    /// 進めたステップ数の上限
    pub limit: u64,
}

impl fmt::Display for AdvanceLimit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ステップ進めても入力待ちにも決着にもなりません(ルールが進行を止めていない可能性があります)",
            self.limit
        )
    }
}

impl std::error::Error for AdvanceLimit {}

/// 入力待ち(`AwaitingInput`)か決着(`Finished`)になるまで `step` を進め、そのときの状態を返す。
///
/// すでに `Running` でなければ、1ステップも進めずに返す。`on_step` は 1 ステップごとに、
/// 進めた後のランタイムとそのステップのイベントを受け取る(ログ用)。
/// `limit` ステップ進めても `Running` のままなら `AdvanceLimit` を返す。
///
/// # Errors
///
/// `limit` ステップ進めても `Running` のままのとき(`AdvanceLimit`)。
pub fn advance<R, B>(
    runtime: &mut B,
    limit: u64,
    on_step: impl FnMut(&B, &[R::Event]),
) -> Result<Status, AdvanceLimit>
where
    R: RuleSet,
    B: Runtime<R>,
{
    advance_by::<R, B>(runtime, R::status, limit, on_step)
}

/// `advance` の、状態から `Status` を求める関数を渡す版(外周の内部用)。
pub(crate) fn advance_by<R, B>(
    runtime: &mut B,
    status: fn(&R::State) -> Status,
    limit: u64,
    mut on_step: impl FnMut(&B, &[R::Event]),
) -> Result<Status, AdvanceLimit>
where
    R: RuleSet,
    B: Runtime<R>,
{
    for _ in 0..limit {
        let now = status(runtime.state());
        if now != Status::Running {
            return Ok(now);
        }
        let events = runtime.step();
        on_step(runtime, &events);
    }
    match status(runtime.state()) {
        Status::Running => Err(AdvanceLimit { limit }),
        other => Ok(other),
    }
}
