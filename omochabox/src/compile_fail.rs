//! A doctest-only module that checks, the way a user would write it (through `omochabox`), that declarations
//! breaking the conventions are compile errors. It is compiled only for `cargo test --doc` and does not
//! appear in the documentation. Each example writes its own `fn main`: without it the whole example is wrapped
//! in a `main`, and `use super::*` fails for an unrelated reason.
//! The wording of each error is pinned by the unit tests of `omochabox-macros`.
//!
//! The baseline (this one compiles):
//!
//! ```
//! #[derive(Clone, Debug)]
//! pub struct S;
//! pub type Outcome = omochabox::Outcome<S, ()>;
//!
//! #[omochabox::rules]
//! pub mod rules {
//!     use super::*;
//!     #[rule(command)]
//!     pub fn add(state: S, n: u32) -> Outcome { let _ = n; Outcome::unchanged(state) }
//!     #[rule(on_step, order = 1)]
//!     pub fn tick(state: S) -> Outcome { Outcome::unchanged(state) }
//! }
//!
//! #[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
//! #[arg(prefix = "u")]
//! pub struct UnitId(u32);
//! # fn main() {}
//! ```
//!
//! Taking the state by reference:
//!
//! ```compile_fail
//! #[derive(Clone, Debug)]
//! pub struct S;
//! pub type Outcome = omochabox::Outcome<S, ()>;
//!
//! #[omochabox::rules]
//! pub mod rules {
//!     use super::*;
//!     #[rule(command)]
//!     pub fn add(state: &S, n: u32) -> Outcome { todo!() }
//! }
//! # fn main() {}
//! ```
//!
//! `on_step` without `order`:
//!
//! ```compile_fail
//! #[derive(Clone, Debug)]
//! pub struct S;
//! pub type Outcome = omochabox::Outcome<S, ()>;
//!
//! #[omochabox::rules]
//! pub mod rules {
//!     use super::*;
//!     #[rule(on_step)]
//!     pub fn tick(state: S) -> Outcome { Outcome::unchanged(state) }
//! }
//! # fn main() {}
//! ```
//!
//! Using a built-in script word as a command name:
//!
//! ```compile_fail
//! #[derive(Clone, Debug)]
//! pub struct S;
//! pub type Outcome = omochabox::Outcome<S, ()>;
//!
//! #[omochabox::rules]
//! pub mod rules {
//!     use super::*;
//!     #[rule(command)]
//!     pub fn step(state: S) -> Outcome { Outcome::unchanged(state) }
//! }
//! # fn main() {}
//! ```
//!
//! `derive(Arg)` for a numbered id without `prefix`:
//!
//! ```compile_fail
//! #[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
//! pub struct UnitId(u32);
//! # fn main() {}
//! ```
