//! チュートリアル第4回: 森のおつかい(シーンのある RPG・行動駆動。1コマンド = 1手)。
//!
//! 村の長老に頼まれ、森の奥のヌシを倒して薬草を持ち帰る。3つのシーンを3通りに書き分けている:
//! - 村 = 局面の列挙(`errand.rs` の `Phase::Town`)
//! - 森 = 関数に切り出す(`field.rs`)
//! - 戦闘 = ルール集合を入れ子にする(`battle.rs`。単独でも台本・テストができる)
//!
//! 通常戦とヌシ戦は1つの戦闘のルール集合にまとめ、差分を敵の定義の表(`data.rs`)と
//! 敵の行動を決める関数(`battle::foe_action`)に閉じ込めている。
//! 仕様は `SPEC.md`(ルール ID R-xxx / B-xxx・計算式 K-xx・不変条件 I-xx)。
//! ルールのファイル(`narration.rs` 以外)は描画・入力・音・runtime を含まない。

#![forbid(unsafe_code)]
// 決定論のため、ルールでは浮動小数の演算を使わない。HashMap・時刻の取得は clippy.toml で禁止。
#![deny(clippy::float_arithmetic)]

pub mod battle;
pub mod check;
pub mod data;
pub mod errand;
pub mod field;
pub mod narration;

pub use narration::ENTRIES;
