//! 伏せて出す数字の勝負の CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p tutorial-duel -- duel examples/tutorial/02-duel/scenarios/<台本>.scn [--as p1|p2|spectator]
//!   cargo run -p tutorial-duel -- duel --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(tutorial_duel::ENTRIES)
}
