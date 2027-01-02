//! Execution logs: text for people, JSON Lines for AI and tools.
//! The wording lives in each rule set's implementation of `Narrate`.
//!
//! The contents are split into files, but the public paths stay `omochabox_runtime::report::…`.
//! - `narrate`: the display traits (`Narrate` / `NarrateAs`) and the default display
//! - `record`: log records (the form between running a script and printing it)
//! - `exec`: runs a script and makes records
//! - `render`: turns records into text logs and jsonl

use omochabox::Visibility;

use crate::runtime::Runtime;
use crate::scenario::ScenarioError;

mod exec;
mod narrate;
mod record;
mod render;

use exec::run_inner;
pub(crate) use exec::Lens;
pub use narrate::{
    CommandOf, DebugText, EventOf, Narrate, NarrateAs, RoleOf, StartFn, Starts, StateOf,
};
pub(crate) use render::json_str;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
/// The output format of a log
pub enum Format {
    /// A formatted log for people
    Text,
    /// JSON Lines for AI and tools (one record per line)
    JsonLines,
    /// The text log without the operations that produced no (visible) events. For the expected logs of long scripts
    /// exported from a bot's commands. `show` lines and the ending are kept
    Brief,
}

/// Runs a script on the given runtime, which can be swapped, and returns the log.
///
/// If the rule set declares `#[rule(status)]`, the progress of the game (waiting for input, finished) is used:
/// - `advance` / `step until finished` in a script can run until input is needed or the game ends
///   (without the declaration, these lines are errors when the script is read)
/// - When the game ends, the result is logged once (`finished`). After that, `step` and the fast-forward of `@T` do
///   nothing, but commands are still applied
///
/// If it declares `#[rule(clock)]`, the headings of the log show the in-game time.
///
/// # Errors
///
/// If the script cannot be read (a format error, an unknown command, a bad argument, an unregistered starting
/// position and so on), or a bounded advance (`step until … max N`) exceeds its limit. Errors have a line number.
pub fn run<N: Narrate, B: Runtime<N::Rules>>(
    source: &str,
    runtime: B,
    format: Format,
) -> Result<String, ScenarioError>
where
    EventOf<N>: std::fmt::Debug,
{
    run_inner::<N, B>(source, runtime, format, None)
}

/// `run`, with the log as `role` sees it (`None` is the referee).
///
/// Events and commands are hidden according to `Visibility::event_scope` / `command_scope`, and `show` uses
/// `NarrateAs::state_as`. Everyone sees the ending (`finished`).
///
/// # Errors
///
/// If the script cannot be read (a format error, an unknown command, a bad argument, an unregistered starting
/// position and so on), or a bounded advance (`step until … max N`) exceeds its limit. Errors have a line number.
pub fn run_as<N: NarrateAs, B: Runtime<N::Rules>>(
    source: &str,
    runtime: B,
    format: Format,
    role: Option<&RoleOf<N>>,
) -> Result<String, ScenarioError>
where
    N::Rules: Visibility,
    EventOf<N>: std::fmt::Debug,
{
    let Some(role) = role else {
        return run::<N, B>(source, runtime, format);
    };
    let event = |e: &EventOf<N>| <N::Rules as Visibility>::event_scope(e).seen_by(Some(role));
    let command = |c: &CommandOf<N>| <N::Rules as Visibility>::command_scope(c).seen_by(Some(role));
    let state = |s: &StateOf<N>| N::state_as(s, role);
    let lens = Lens::<N> {
        event: &event,
        command: &command,
        state: &state,
    };
    run_inner::<N, B>(source, runtime, format, Some(&lens))
}
