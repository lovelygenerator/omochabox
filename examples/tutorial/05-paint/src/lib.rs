//! チュートリアル第5回: 2人の陣取り(リアルタイムの2人対戦。1ステップ = 1ティック)。
//!
//! 2人がそれぞれ筆を動かし、通ったマスを自分の色に塗る。600 ティックで塗ったマスが多いほうの勝ち。
//! コマンドは筆の意図(次の向き・ダッシュ)だけを変え、筆の移動とぶつかりはステップでまとめて解決する
//! (同時解決)。だから同じティックの2人の入力は、届いた順・席の番号によらず同じ結果になる。
//! 通信で揃えるための写し(`Wire`)と差分(`Diff`)は `paint/sync.rs`。
//! 仕様は `SPEC.md`(ルール ID R-xxx・不変条件 I-xx)。
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない。HashMap・時刻の取得は clippy.toml で禁止。
#![deny(clippy::float_arithmetic)]

pub mod check;
pub mod narration;
pub mod paint;

pub use narration::ENTRIES;
