//! チュートリアル第1回: かえるの川わたり(1人・ティック制。1ステップ = 1ティック)。
//!
//! 走る車と流れる丸太を避けて川を渡り、向こう岸の4つの巣を全部うめる。
//! 仕様は `SPEC.md`(ルール ID R-xxx・計算式 K-xx・不変条件 I-xx)。
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない。HashMap・時刻の取得は clippy.toml で禁止。
#![deny(clippy::float_arithmetic)]

pub mod check;
pub mod frog;
pub mod narration;

pub use narration::ENTRIES;
