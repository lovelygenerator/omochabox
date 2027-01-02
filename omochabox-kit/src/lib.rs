//! Reusable parts for omochabox rules.
//!
//! The parts are pure functions and small value types that need no naming of their own. They emit no events and just
//! return results. Keep them as fields of your aggregate (the one value that is your state). They follow the same
//! rules of determinism: integers only, no `HashMap`, and randomness comes in as an [`omochabox::Rng`] argument.
//!
//! - [`grid`]: [`Grid`] for boards of a fixed width and height, and [`DynGrid`], which holds its size as a value.
//!   Neighbors are chosen by a type that implements [`Neighborhood`] ([`Four`] / [`Eight`])
//! - [`streams`]: [`split`](streams::split) makes non-overlapping random streams, one per purpose, from one seed
//! - [`agenda`]: [`Agenda`] keeps what happens at which turn

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(clippy::missing_errors_doc, clippy::missing_panics_doc)]
#![warn(clippy::too_many_lines)]

pub mod agenda;
pub mod grid;
pub mod streams;

pub use agenda::{Agenda, Entry};
pub use grid::{Coord, DynGrid, Eight, Four, Grid, Neighborhood};
