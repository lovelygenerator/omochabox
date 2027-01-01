//! チュートリアル第2回: 伏せて出す数字の勝負(ターン制の2人。同時の入力と隠れ情報)。
//!
//! 2人が 1〜8 の札を1枚ずつ伏せて出し、大きいほうがめくられた賞品を取る。8回で得点の多いほうの勝ち。
//! 2人とも出すまで結果は出ない(待っているのは出していない席だけ。`Status::awaiting_from`)。
//! 出した札は開くまで相手と観戦者に見えない(`Visibility`)。見え方は `duel/view.rs`。
//! 仕様は `SPEC.md`(ルール ID R-xxx・不変条件 I-xx)。
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない。HashMap・時刻の取得は clippy.toml で禁止。
#![deny(clippy::float_arithmetic)]

pub mod check;
pub mod duel;
pub mod narration;

pub use narration::ENTRIES;
