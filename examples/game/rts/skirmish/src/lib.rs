//! 見本 skirmish: 拠点と生産・3種の相性・霧のある2人の小さな RTS(仕様は SPEC.md)。
//!
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。
//! 表示文言は `narration.rs`(`Narrate`)に置く。用語は SPEC.md の用語集に従う。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない(整数・newtype で書く)。
// HashMap・時刻の取得はこのクレートの clippy.toml で禁止している。
#![deny(clippy::float_arithmetic)]

pub mod bot;
pub mod check;
pub mod hp;
pub mod narration;
pub mod skirmish;

pub use hp::Hp;

pub use narration::ENTRIES;
