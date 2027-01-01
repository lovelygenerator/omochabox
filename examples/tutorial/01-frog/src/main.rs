//! かえるの川わたりの CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p tutorial-frog -- frog examples/tutorial/01-frog/scenarios/<台本>.scn [--format text|jsonl|brief]
//!   cargo run -p tutorial-frog -- frog --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(tutorial_frog::ENTRIES)
}
