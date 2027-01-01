//! # omochabox-cli
//!
//! **English**: A catalog of game mechanics for [omochabox](https://docs.rs/omochabox). Each entry puts the
//! rules into words and lists the terms it uses (name, aliases, code identifier, meaning), so that people,
//! AI assistants and code share one vocabulary for a game. `cargo omochabox` searches the catalog, prints the
//! glossary, adds term links to Markdown documents, and generates one-time scaffolding (rules, an invariant
//! test and a scenario script) for the patterns. No dependencies beyond the standard library.
//!
//! メカニクスのカタログ。各項目はルールを言葉にした説明と、そこで使う用語(名前・別名・コードの識別子・意味)を持つ。
//! 人と生成AIとコードが、同じ言葉でゲームのルールを話せるようにする(ゲームのユビキタス言語)。
//!
//! - カタログ [`CATALOG`] と検索 [`search`]: 目的からメカニクスを探す(`cargo omochabox pattern search 時間`)
//! - 用語集 [`Glossary`]: カタログの用語と、文書の用語集の表(`| 日本語 | 識別子 | 説明 |`)をまとめ、
//!   Markdown の文書の用語に説明へのリンクを付ける(`cargo omochabox annotate notes.md`)
//! - 足場の生成 [`scaffold::generate`]:(状態機械・待ち時間・資源)から、ルール・不変条件のテスト・台本を一度だけ生成する
//!   (`cargo omochabox pattern apply state-machine --name door`)
//!
//! - ゲームのワークスペースの雛形 [`project::new_project`]: ルール・表示と CLI・台本・AI 向けの指示書と設計書の雛形
//!   (`cargo omochabox new my-game`)。その中で足場を生成すると、モジュールと CLI の登録まで足す
//!
//! 機械が読むときは各コマンドに `--json` を付ける(1行の JSON)。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod catalog;
pub mod glossary;
pub mod json;
pub mod project;
pub mod scaffold;
mod search;
pub mod text;

pub use catalog::{find, Kind, Mechanic, Param, Term, CATALOG};
pub use glossary::{Entry, Glossary};
pub use search::search;

/// 先頭の BOM(Windows のエディタなどが付ける)を除いた文書。
pub(crate) fn without_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}
