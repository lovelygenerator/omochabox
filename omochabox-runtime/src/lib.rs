//! The runtime for omochabox: it runs rule sets (`omochabox::RuleSet`) and builds everything around them,
//! so each game writes only its rules. `Runtime` stores the state and applies commands and steps
//! (`ValueRuntime`, the recording `Recorded`, the diff-tracking `delta::Tracked`); `scenario` reads
//! scenario scripts; `report` writes logs as text for people or JSON Lines for AI and tools, with
//! wording supplied by your `Narrate` implementation; `cli` is a ready-made command-line runner;
//! `testing` provides invariant fuzzing (`Fuzz`), coverage checks, playtesting bots (`Policy`,
//! `Lookahead`), result tallies (`Tally`), strategy matchup tables (`Matchup`, `Seating` for three or more seats), choice-breadth counts (`Choices`) and lead-change/closeness metrics (`Swing`); `sync` and `net` provide deterministic ordering,
//! state hashes, snapshots and a minimal lockstep protocol. The rest of the documentation is in Japanese.
//!
//! omochabox のランタイム: ルール(`omochabox::RuleSet`)を実行し、外周を組む。ルールは書かない。
//!
//! - `runtime`  : ルールを実行して状態を保存するアダプタ(`Runtime` トレイト)。差し替え可能
//! - `scenario` : 台本の書式(どのルール集合にも共通)
//! - `report`   : 実行ログ(テキスト / JSON Lines)と、表示の `Narrate` トレイト
//! - `cli`      : 台本を実行する CLI(`sim`)の本体。ルール集合を登録して `cli::main` を呼ぶだけ
//! - `diagram`  : 状態遷移図(Mermaid)の自動生成
//! - `progress`: 入力待ち・決着まで進める `advance`(ルール集合が `#[rule(status)]` を宣言したとき)
//! - `sync`     : オンライン対応の土台(コマンドの並び順規則・状態ハッシュ・スナップショット)
//! - `testing`  : 不変条件テストの補助(固定シードのランダム操作列)
//!
//! 外周は `RuleSet`(`#[rules]` が生成)と `Runtime` だけを使い、題材ごとの分岐を書かない。
//!
//! # 最小の使い方
//!
//! ```
//! use omochabox::{rules, RuleSet};
//! use omochabox_runtime::{Runtime, ValueRuntime};
//!
//! #[derive(Clone, PartialEq, Debug, Default)]
//! pub struct Counter(u32);
//!
//! #[derive(Clone, PartialEq, Debug)]
//! pub enum Event {
//!     Added(u32),
//! }
//!
//! pub type Outcome = omochabox::Outcome<Counter, Event>;
//!
//! #[rules]
//! pub mod rules {
//!     use super::*;
//!
//!     #[rule(command)]
//!     pub fn add(state: Counter, amount: u32) -> Outcome {
//!         Outcome::only_event(Counter(state.0 + amount), Event::Added(amount))
//!     }
//! }
//!
//! fn main() {
//! let mut rt = ValueRuntime::<rules::Rules>::from_state(Counter::default());
//! let events = rt.command(rules::Rules::parse_line("add 3").unwrap());
//! assert_eq!(events, vec![Event::Added(3)]);
//! rt.step();
//! assert_eq!((rt.tick(), rt.state()), (1, &Counter(3)));
//! }
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]
// 公開 API の `Result` と panic の条件をドキュメントに書く(crates.io の公開に向けて)
#![warn(clippy::missing_errors_doc, clippy::missing_panics_doc)]
// 1関数 100 行まで(読める大きさに保つ)
#![warn(clippy::too_many_lines)]

pub mod cli;
pub mod delta;
pub mod diagram;
pub mod net;
pub mod progress;
pub mod report;
pub mod runtime;
pub mod scenario;
pub mod sync;
pub mod testing;

pub use report::{DebugText, Format, Narrate, NarrateAs, Starts};
pub use runtime::{replay, Recorded, Runtime, ValueRuntime};
