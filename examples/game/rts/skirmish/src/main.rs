//! skirmish のCLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p game-rts-skirmish -- skirmish examples/game/rts/skirmish/scenarios/<台本>.scn [--format text|jsonl]
//!   cargo run -p game-rts-skirmish -- skirmish --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(game_rts_skirmish::ENTRIES)
}
