//! Helpers for invariant tests.
//!
//! They let you write, in a few lines, a test that runs random sequences of operations (commands and step rules) from
//! fixed seeds and checks after each operation that the invariant `check` still holds.
//!
//! ```ignore
//! use omochabox_runtime::testing::Fuzz;
//!
//! #[test]
//! fn invariants_hold_for_random_commands() {
//!     Fuzz::<rules::Rules>::new()
//!         .seeds(1..=300)
//!         .steps(400)
//!         .command(|rng, state| random_command(rng, state))
//!         .check(check)   // fn(&before, &after, &events) -> Result<(), String>
//!         .run();
//! }
//! ```
//!
//! - Randomness comes from a xorshift without external crates. The same seed always gives the same sequence
//! - When an invariant breaks, the test fails with the seed, the move number, the operation, the state before it and the
//!   history. It adds a shrunk reproduction, in the form of a script ([`Fuzz::shrink`])
//! - Step rules are checked one at a time by default. To check only once, after the whole step, use
//!   `check_each_rule(false)`
//! - If a command in `COMMANDS` was never generated, the test fails, which catches commands you forgot to add to the
//!   generating function. Staging commands (`#[rule(command, staging)]`) are exempt, and commands that the starting
//!   position does not allow are left out with `uncovered(["start"])`
//! - To check differently by the last operation (a command, one rule, a whole step), use `check_op` ([`Op`])
//! - Each seed runs twice, and the test fails if the operations, the events or the final state (their `Debug` output)
//!   differ. This checks determinism, which the iteration order of `HashMap`/`HashSet`, the clock or outside randomness
//!   would break. So a `command` function must use only the generator and the state it is given.
//!   `determinism(false)` turns this off
//! - To check that every command and kind of event appeared across a bot (`policy`), several `Fuzz` runs and scripts, use
//!   [`Coverage`]
//! - To look for a seed that satisfies a condition: [`Fuzz::find`]. To turn a bot's commands into a script:
//!   [`FuzzRun::scenario`] (give the starting command with [`Fixed::then`])
//! - Write a bot that copies the state and tries moves with [`Lookahead`]. If the rule set implements
//!   `omochabox::Reseed`, [`Lookahead::reseeded`] tries them without seeing the random future
//! - To apply commands and steps one at a time in hand-written tests, with invariants: [`Driver`]
//! - To count the results of a bot's runs and the distribution of their attributes: [`Tally`]
//! - To count how commands are used, the share of rejected ones ([`Fuzz::ignored`]) and the number of options
//!   ([`Fuzz::options`]): [`Choices`]
//! - To play bots on two sides against each other in every combination, for a table of win rates, the advantage of a side,
//!   dominated strategies and cycles: [`Matchup`]
//! - To assign strategies to the seats of a table of three or more, for the first-place rate and mean place of each
//!   strategy, the advantage of a seat and pairwise comparisons: [`Seating`]
//! - To record who is ahead along the way ([`Fuzz::trace`]) and count lead changes, the share of close games and so on:
//!   [`Swing`] / [`Tally::swings`]
//! - To record the reached states ([`Fuzz::reach`]) and count the distinct ones and how they grow with each run:
//!   [`Reach`]
//! - To let bots per role ([`RolePolicy`]) play with only the state as their role sees it and the events it saw: [`Seats`]
//!   (for rule sets that implement `omochabox::Observe`)
//! - Whether commands round-trip through the one-line format: `Fuzz` checks it by default. To check by hand, use
//!   [`assert_round_trip`]
mod choices;
mod coverage;
mod driver;
mod fuzz;
mod matchup;
mod parallel;
mod policy;
mod reach;
mod rng;
mod seating;
mod seats;
mod snapshot;
mod swing;
mod tally;
#[cfg(test)]
mod tests;

pub use choices::{Choices, Usage};
pub use coverage::{event_kind, Coverage};
pub use driver::Driver;
pub use fuzz::{assert_round_trip, Fuzz, FuzzRun, Op};
pub use matchup::{Matchup, Record, Side};
pub use parallel::parallel;
pub use policy::{Fixed, Lookahead, Policy, Then};
pub use reach::Reach;
pub use rng::Rng;
pub use seating::{Placing, Seating};
pub use seats::{seen_by, RolePolicy, Seats};
pub use snapshot::{assert_snapshots, scenario_paths};
pub use swing::Swing;
pub use tally::{Stats, Tally, UNFINISHED};
