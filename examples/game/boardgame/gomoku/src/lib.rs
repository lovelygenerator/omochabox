//! 五目並べ: 15×15 の盤に交互に石を置き、先に5つ並べた側が勝つ2人の対戦(完全情報・乱数なしのターン制)。
//!
//! 盤・並び・禁じ手の判定は `gomoku/board.rs`、ルールは `gomoku.rs`、対戦の遊び手は `bot.rs`。
//! 仕様は `SPEC.md`(ルール ID R-xxx・不変条件 I-xx)。
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない。HashMap・時刻の取得は clippy.toml で禁止。
#![deny(clippy::float_arithmetic)]

pub mod bot;
pub mod gomoku;
pub mod narration;

pub use narration::ENTRIES;
