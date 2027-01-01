//! 全コマンド・全理由・全結果が使われたか確かめる の CLI。
//!
//!   cargo run -p tip-coverage -- safe examples/tips/coverage/scenarios/<台本>.scn

fn main() -> std::process::ExitCode {
    omochabox_runtime::cli::main(safe::ENTRIES)
}
