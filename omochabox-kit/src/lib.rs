//! omochabox のルールで使い回す部品。
//!
//! 部品は命名の要らない純粋関数と小さな値型で、イベントを出さず結果を返す。状態は利用者の集約
//! (1つの値)のフィールドとして持つ。決定論の規約(整数だけ・`HashMap` なし・乱数は
//! [`omochabox::Rng`] を引数で受け取る)を部品にも当てる。
//!
//! - [`grid`]: 幅と高さが決まった盤の格子 [`Grid`]と、大きさを値で持つ [`DynGrid`]。隣の取り方は [`Neighborhood`]
//!   を実装した型([`Four`] / [`Eight`])で選ぶ
//! - [`streams`]: 1つのシードから、用途ごとに重ならない乱数の流れを作る [`split`](streams::split)
//! - [`agenda`]: 何手目に何が起きるかの予定表 [`Agenda`]

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(clippy::missing_errors_doc, clippy::missing_panics_doc)]
#![warn(clippy::too_many_lines)]

pub mod agenda;
pub mod grid;
pub mod streams;

pub use agenda::{Agenda, Entry};
pub use grid::{Coord, DynGrid, Eight, Four, Grid, Neighborhood};
