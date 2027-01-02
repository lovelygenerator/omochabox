//! Helpers that use the progress of a game (`RuleSet::status`, declared with `#[rule(status)]`).
//!
//! `advance` runs `step` until the game waits for input or ends. It is the basis of `advance` in scripts and of
//! tallies over many seeds.

use omochabox::__tr as tr;
use std::fmt;

use omochabox::{RuleSet, Status};

use crate::runtime::Runtime;

/// The default step limit of `advance`: a safety net that catches rules that never end and never wait for input.
pub const ADVANCE_LIMIT: u64 = 100_000;

/// The game neither waited for input nor ended within the limit.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AdvanceLimit {
    /// The maximum number of steps
    pub limit: u64,
}

impl fmt::Display for AdvanceLimit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}", tr!("still neither awaiting input nor finished after {} steps (the rules may never stop the game)", "{} ステップ進めても入力待ちにも決着にもなりません(ルールが進行を止めていない可能性があります)",
            self.limit
        ))
    }
}

impl std::error::Error for AdvanceLimit {}

/// Runs `step` until the game waits for input (`AwaitingInput`) or ends (`Finished`), and returns that status.
///
/// If the status is already something other than `Running`, it returns without advancing. After each step,
/// `on_step` receives the runtime and the events of that step (for logging). If the status is still `Running` after
/// `limit` steps, it returns `AdvanceLimit`.
///
/// # Errors
///
/// If the status is still `Running` after `limit` steps (`AdvanceLimit`).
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

/// `advance` with the function that gets the `Status` from a state passed in (internal).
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
