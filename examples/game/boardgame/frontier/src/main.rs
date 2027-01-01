//! frontier の CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p game-boardgame-frontier -- frontier examples/game/boardgame/frontier/scenarios/<台本>.scn [--format text|jsonl|brief]
//!   cargo run -p game-boardgame-frontier -- frontier <台本> --as spectator   (観戦者視点。手札・計画カードの種類を伏せる)
//!   cargo run -p game-boardgame-frontier -- frontier <台本> --as p3          (席の視点。自分の分だけ見える)
//!   cargo run -p game-boardgame-frontier -- frontier --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(game_boardgame_frontier::ENTRIES)
}
