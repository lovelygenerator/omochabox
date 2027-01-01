//! 見る人ごとに伏せる の CLI。
//!
//!   cargo run -p tip-roles -- hide examples/tips/roles/scenarios/<台本>.scn

fn main() -> std::process::ExitCode {
    omochabox_runtime::cli::main(hide::ENTRIES)
}
