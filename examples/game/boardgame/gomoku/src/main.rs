//! 五目並べの CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p game-boardgame-gomoku -- gomoku examples/game/boardgame/gomoku/scenarios/<台本>.scn
//!   cargo run -p game-boardgame-gomoku -- gomoku --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(game_boardgame_gomoku::ENTRIES)
}
