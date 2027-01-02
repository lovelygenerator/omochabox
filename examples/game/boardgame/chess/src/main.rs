//! チェスの CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p game-boardgame-chess -- chess examples/game/boardgame/chess/scenarios/<台本>.scn
//!   cargo run -p game-boardgame-chess -- chess --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(game_boardgame_chess::ENTRIES)
}
