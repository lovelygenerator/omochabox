//! # omochabox-cli
//!
//! **English**: A catalog of game mechanics for [omochabox](https://docs.rs/omochabox). Each entry puts the
//! rules into words and lists the terms it uses (name, aliases, code identifier, meaning), so that people,
//! AI assistants and code share one vocabulary for a game. `cargo omochabox` searches the catalog, prints the
//! glossary, adds term links to Markdown documents, and generates one-time scaffolding (rules, an invariant
//! test and a scenario script) for the patterns. No dependencies beyond the standard library.
//!
//! A catalog of game mechanics. Each entry has its rules in words and the terms they use (name, aliases, identifier in
//! code and meaning), so that people, generative AI and code can talk about the rules of a game in the same words (the
//! ubiquitous language of the game). The contents of the catalog and the generated files are in Japanese for now.
//!
//! - The catalog [`CATALOG`] and its search [`search`]: find a mechanic by purpose (`cargo omochabox pattern search 時間`)
//! - The glossary [`Glossary`]: combines the terms of the catalog with the glossary tables of your documents
//!   (`| 日本語 | 識別子 | 説明 |`), and links the terms in Markdown documents to their descriptions
//!   (`cargo omochabox annotate notes.md`)
//! - Scaffolds [`scaffold::generate`] (state machine, cooldown, resource): generate the rules, invariant tests and a
//!   script once
//!   (`cargo omochabox pattern apply state-machine --name door`)
//!
//! - The template of a game workspace [`project::new_project`]: rules, display and CLI, scripts, instructions for AI and a
//!   design document (`cargo omochabox new my-game`). A scaffold generated inside it is also registered as a module and in
//!   the CLI
//!
//! For machines, every command takes `--json` (one line of JSON).
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod catalog;
pub mod glossary;
pub mod json;
mod lang;
pub mod project;
pub mod scaffold;
mod search;
pub mod text;

pub use catalog::{find, Kind, Mechanic, Param, Term, CATALOG};
pub use glossary::{Entry, Glossary};
pub use search::search;

/// A document without the BOM at its start (added by some editors on Windows).
pub(crate) fn without_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}
