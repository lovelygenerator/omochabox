//! ゲームの中の時刻で台本を書く の CLI。
//!
//!   cargo run -p tip-clock -- oven examples/tips/clock/scenarios/<台本>.scn

fn main() -> std::process::ExitCode {
    omochabox_runtime::cli::main(oven::ENTRIES)
}
