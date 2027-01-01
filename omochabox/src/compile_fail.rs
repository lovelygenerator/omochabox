//! 規約に反する宣言がコンパイルエラーになることを、利用者と同じ使い方(`omochabox` 経由)で確かめる
//! doctest だけのモジュール(`cargo test --doc` のときだけコンパイルされ、ドキュメントには出ない)。
//! 各例は `fn main` を自分で書く(書かないと全体が `main` に包まれ、`use super::*` が別の理由で失敗してしまう)。
//! エラーの文言は `omochabox-macros` の単体テストで1件ずつ固定している。
//!
//! 比べる基準(これはコンパイルできる):
//!
//! ```
//! #[derive(Clone, Debug)]
//! pub struct S;
//! pub type Outcome = omochabox::Outcome<S, ()>;
//!
//! #[omochabox::rules]
//! pub mod rules {
//!     use super::*;
//!     #[rule(command)]
//!     pub fn add(state: S, n: u32) -> Outcome { let _ = n; Outcome::unchanged(state) }
//!     #[rule(on_step, order = 1)]
//!     pub fn tick(state: S) -> Outcome { Outcome::unchanged(state) }
//! }
//!
//! #[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
//! #[arg(prefix = "u")]
//! pub struct UnitId(u32);
//! # fn main() {}
//! ```
//!
//! 状態を参照で受け取る:
//!
//! ```compile_fail
//! #[derive(Clone, Debug)]
//! pub struct S;
//! pub type Outcome = omochabox::Outcome<S, ()>;
//!
//! #[omochabox::rules]
//! pub mod rules {
//!     use super::*;
//!     #[rule(command)]
//!     pub fn add(state: &S, n: u32) -> Outcome { todo!() }
//! }
//! # fn main() {}
//! ```
//!
//! `on_step` に `order` がない:
//!
//! ```compile_fail
//! #[derive(Clone, Debug)]
//! pub struct S;
//! pub type Outcome = omochabox::Outcome<S, ()>;
//!
//! #[omochabox::rules]
//! pub mod rules {
//!     use super::*;
//!     #[rule(on_step)]
//!     pub fn tick(state: S) -> Outcome { Outcome::unchanged(state) }
//! }
//! # fn main() {}
//! ```
//!
//! 台本の組み込みの語をコマンド名にする:
//!
//! ```compile_fail
//! #[derive(Clone, Debug)]
//! pub struct S;
//! pub type Outcome = omochabox::Outcome<S, ()>;
//!
//! #[omochabox::rules]
//! pub mod rules {
//!     use super::*;
//!     #[rule(command)]
//!     pub fn step(state: S) -> Outcome { Outcome::unchanged(state) }
//! }
//! # fn main() {}
//! ```
//!
//! 番号の `derive(Arg)` に `prefix` がない:
//!
//! ```compile_fail
//! #[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
//! pub struct UnitId(u32);
//! # fn main() {}
//! ```
