//! delve の CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p game-roguelike-delve -- delve examples/game/roguelike/delve/scenarios/<台本>.scn [--format text|jsonl]
//!   cargo run -p game-roguelike-delve -- delve <台本> --as player   (プレイヤー視点。未識別の名前・視界の外の敵を出さない)
//!   cargo run -p game-roguelike-delve -- delve --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(game_roguelike_delve::ENTRIES)
}
