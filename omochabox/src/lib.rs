//! # omochabox
//!
//! *The fun is in the rules.* This is the core crate for writing game mechanics as pure functions:
//! a rule takes the whole state by value and returns the new state plus the events that happened
//! (`Outcome`). Declare rules inside a module with `#[rules]` (`#[rule(command)]` for operations from
//! outside, `#[rule(on_step, order = N)]` for what happens every step); the macro generates the
//! `Command` enum and a `RuleSet` implementation. This crate has no rendering, input, audio or assets,
//! and no runtime dependencies besides the macro crate. Running rules, scenario scripts, logs, the CLI
//! and testing helpers live in `omochabox-runtime`. Also here: the deterministic `Rng`, role-based
//! visibility (`Visibility` / `Scope` / `Observe`), progress (`Status`), and line-based serialization (`Wire` / `Diff`).
//! For a guided introduction, see the
//! [repository](https://github.com/lovelygenerator/omochabox#readme) (the guide and the reference are in Japanese,
//! with a one-page [English summary](https://github.com/lovelygenerator/omochabox/blob/main/docs/guide/en.md)).
//!
//! ```
//! use omochabox::{rules, RuleSet};
//!
//! #[derive(Clone, Copy, PartialEq, Debug, Default)]
//! pub struct Counter(u32);
//!
//! #[derive(Clone, Copy, PartialEq, Debug)]
//! pub enum Event {
//!     Added(u32),
//! }
//!
//! pub type Outcome = omochabox::Outcome<Counter, Event>;
//!
//! #[rules]
//! pub mod rules {
//!     use super::*;
//!
//!     /// An action from outside
//!     #[rule(command)]
//!     pub fn add(state: Counter, amount: u32) -> Outcome {
//!         Outcome::only_event(Counter(state.0 + amount), Event::Added(amount))
//!     }
//!
//!     /// Applied every step, in `order`
//!     #[rule(on_step, order = 1)]
//!     pub fn tick(state: Counter) -> Outcome {
//!         Outcome::unchanged(state)
//!     }
//! }
//!
//! fn main() {
//!     let command = rules::Rules::parse_line("add 3").unwrap();
//!     let out = rules::Rules::handle(Counter::default(), command);
//!     assert_eq!(out.state, Counter(3));
//!     assert_eq!(out.events, vec![Event::Added(3)]);
//! }
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]
// 公開 API の `Result` と panic の条件をドキュメントに書く(crates.io の公開に向けて)
#![warn(clippy::missing_errors_doc, clippy::missing_panics_doc)]
// 1関数 100 行まで(読める大きさに保つ)
#![warn(clippy::too_many_lines)]

#[cfg(doctest)]
mod compile_fail;
mod lang;
pub mod rng;
pub mod rule;
pub mod wire;

pub use lang::Lang;
pub use omochabox_macros::{rules, Arg};
pub use rng::Rng;
pub use rule::{
    quote_arg, split_line, Arg, AttrValue, CommandSpec, Observe, Outcome, OutcomeParts,
    ParseCommandError, ParseKeyError, Reseed, RuleOf, RuleSet, Scope, Seen, SplitLineError, Status,
    StepRule, Traced, TracedParts, Visibility,
};
pub use wire::{Diff, Wire, WireError};
