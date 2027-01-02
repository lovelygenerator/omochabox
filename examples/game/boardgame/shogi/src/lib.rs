//! 将棋: 日本将棋連盟の対局規則による2人の対戦(完全情報・乱数なしのターン制)。
//!
//! - `shogi/piece.rs`: 駒・升・持ち駒・手の表記(`7g7f`・`P*5e`)
//! - `shogi/position.rs`: 局面と合法手(SPEC 7 章)
//! - `shogi/notation.rs`: SFEN と棋譜の表記(`▲７六歩`)
//! - `shogi.rs`: 1局のルール(詰み・千日手・入玉宣言)
//! - `bot.rs`: 対戦の遊び手
//!
//! 仕様は `SPEC.md`(ルール ID R-xxx・不変条件 I-xx)。
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない。HashMap・時刻の取得は clippy.toml で禁止。
#![deny(clippy::float_arithmetic)]

pub mod bot;
pub mod narration;
pub mod shogi;

pub use narration::ENTRIES;
