//! 森のおつかいの CLI。台本を実行して整形ログを出す。
//!
//! 使い方:
//!   cargo run -p tutorial-errand -- errand examples/tutorial/04-errand/scenarios/<台本>.scn [--from forest|boss]
//!   cargo run -p tutorial-errand -- battle examples/tutorial/04-errand/scenarios/battle/<台本>.scn   # 戦闘だけ
//!   cargo run -p tutorial-errand -- errand --commands

use std::process::ExitCode;

fn main() -> ExitCode {
    omochabox_runtime::cli::main(tutorial_errand::ENTRIES)
}
