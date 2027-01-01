//! {{name}} の表示文言と、CLI に並べるルール集合の登録表。
//!
//! 文言を書く前は `DebugText`(`Debug` 表記)で登録する。文言が欲しくなったら表示の型に
//! `omochabox_runtime::Narrate` を実装して差し替える(CLAUDE.md の「sim の作り方」)。

use omochabox_runtime::cli::Entry;

/// CLI とスナップショットのテストが使うルール集合。
pub const ENTRIES: &[Entry] = &[
    {{entries_mark}}
];
