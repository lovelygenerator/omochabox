//! Computer opponents for omochabox games.
//!
//! How a bot thinks is a shared part, and how strong it is and how it likes to play are data. A game writes its legal moves
//! and how good a position looks, lists its opponents in a table, and gets one more opponent for each line it adds.
//!
//! - [`Bot`]: the shape every opponent has. It gets a [`Sight`] (what its role can see) and returns a command. Screens and
//!   tests call the same bot: a screen with [`ask`], a test with `omochabox_runtime::testing::Seats::bot`
//! - [`search`]: lookahead for two players who take turns and see everything ([`Position`])
//! - [`Skill`]: strength. How far it reads, how often it slips, how picky it is
//! - [`Npc`]: an opponent: a name, a [`Skill`] and a style, whose type is your game's own
//!
//! Everything is deterministic: bots draw random numbers only from the [`omochabox::Rng`] they are given, and the amount of
//! thinking is counted in moves, never in time.
//!
//! ```
//! use omochabox_bot::{Look, Npc, Position, Skill};
//!
//! /// Take 1 to 3 stones in turn. Whoever takes the last one wins.
//! struct Stones(u32);
//!
//! impl Position for Stones {
//!     type Move = u32;
//!     fn moves(&self) -> Vec<u32> {
//!         (1..=self.0.min(3)).collect()
//!     }
//!     fn play(&self, take: &u32) -> Self {
//!         Stones(self.0 - take)
//!     }
//!     fn score(&self) -> i32 {
//!         // from the side to move: with no stones left, the other side took the last one
//!         if self.0 == 0 { -100 } else { 0 }
//!     }
//! }
//!
//! const ROSTER: &[Npc<()>] = &[
//!     Npc::new("novice", Skill::new(1).slip(50), ()),
//!     Npc::new("expert", Skill::new(6), ()),
//! ];
//!
//! let expert = ROSTER[1];
//! let mut rng = omochabox::Rng::new(1);
//! assert_eq!(expert.skill.choose(&mut rng, &Stones(7)), Some(3)); // leaves 4
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(clippy::missing_errors_doc, clippy::missing_panics_doc)]
#![warn(clippy::too_many_lines)]

mod bot;
mod npc;
pub mod search;

pub use bot::{ask, Bot, Sight};
pub use npc::{Npc, Skill};
pub use search::{Look, Position};
