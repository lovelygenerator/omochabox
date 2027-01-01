//! カタログの足場を代表的な引数で生成した結果(`omochabox-cli` のテストが、生成し直した中身と同じかを確かめる)。
//!
//! - `door`: `cargo omochabox pattern apply state-machine --name door`
//! - `turret`: `cargo omochabox pattern apply cooldown --name turret`
//! - `purse`: `cargo omochabox pattern apply resource --name purse`
#![deny(clippy::float_arithmetic)]

pub mod door;
pub mod purse;
pub mod turret;
