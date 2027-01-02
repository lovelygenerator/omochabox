//! チェス: FIDE の規則による2人の対戦(完全情報・乱数なしのターン制)。
//!
//! - `chess/piece.rs`: 駒・升・手の表記(`e2e4`)
//! - `chess/position.rs`: 局面と合法手(SPEC 7 章)
//! - `chess/notation.rs`: FEN と棋譜の表記(SAN)
//! - `chess.rs`: 1局のルール(終局・引き分けの請求と提案)
//! - `bot.rs`: 対戦の遊び手
//!
//! 仕様は `SPEC.md`(ルール ID R-xxx・不変条件 I-xx)。
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない。HashMap・時刻の取得は clippy.toml で禁止。
#![deny(clippy::float_arithmetic)]

pub mod bot;
pub mod chess;
pub mod narration;

pub use narration::ENTRIES;
