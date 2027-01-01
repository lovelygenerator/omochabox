//! チュートリアル第3回: 封をした入札の競り(3〜5人のターン制。全員を同時に待つ・一部の人にだけ見える結果・順位)。
//!
//! 3〜5人が、出品される品に封をした入札をする。いちばん高い人が落札して払い、本当の値打ちを知る。
//! 6品の後、所持金 + 値打ちの合計で順位を決める(同点は同じ組)。
//! 人数は `start` で決めるので、役割の一覧(`Visibility::roles`)が状態で変わる。見え方は `auction/view.rs`。
//! 仕様は `SPEC.md`(ルール ID R-xxx・不変条件 I-xx)。
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない。HashMap・時刻の取得は clippy.toml で禁止。
#![deny(clippy::float_arithmetic)]

pub mod auction;
pub mod check;
pub mod narration;

pub use narration::ENTRIES;
