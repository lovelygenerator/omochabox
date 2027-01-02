//! リバーシの CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p game-boardgame-reversi -- reversi examples/game/boardgame/reversi/scenarios/<台本>.scn
//!   cargo run -p game-boardgame-reversi -- reversi --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(game_boardgame_reversi::ENTRIES)
}
