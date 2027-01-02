//! 将棋の CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p game-boardgame-shogi -- shogi examples/game/boardgame/shogi/scenarios/<台本>.scn
//!   cargo run -p game-boardgame-shogi -- shogi --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(game_boardgame_shogi::ENTRIES)
}
