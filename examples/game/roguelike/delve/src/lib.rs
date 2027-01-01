//! 見本の題材 delve: 全10階のローグライク(行動駆動の時間・階ごとの生成・視界と記憶・未識別)。
//!
//! 仕様は `SPEC.md`(ルール ID R-xxx・計算式 K-xx・不変条件 I-xx)。
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない。HashMap・時刻の取得は clippy.toml で禁止。
#![deny(clippy::float_arithmetic)]

pub mod bot;
pub mod delve;
pub mod narration;

pub use narration::ENTRIES;
