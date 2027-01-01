//! 見本の題材 frontier: 2〜4人が六角形の砂漠に野営地・宿場町・街道を建て、資源を集めて交易し、
//! 先に目標点に達した人が勝つボードゲーム(ターン制・行動駆動・隠れ情報あり)。
//!
//! 仕様は `SPEC.md`(ルール ID R-xxx・計算式 K-xx・不変条件 I-xx)。
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない。HashMap・時刻の取得は clippy.toml で禁止。
#![deny(clippy::float_arithmetic)]

pub mod bot;
pub mod frontier;
pub mod narration;

pub use narration::ENTRIES;
