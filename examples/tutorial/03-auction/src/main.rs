//! 封をした入札の競りの CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p tutorial-auction -- auction examples/tutorial/03-auction/scenarios/<台本>.scn [--as p1〜p5|spectator]
//!   cargo run -p tutorial-auction -- auction --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(tutorial_auction::ENTRIES)
}
