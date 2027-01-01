//! 2人の陣取りの CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p tutorial-paint -- paint examples/tutorial/05-paint/scenarios/<台本>.scn
//!   cargo run -p tutorial-paint -- paint --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(tutorial_paint::ENTRIES)
}
