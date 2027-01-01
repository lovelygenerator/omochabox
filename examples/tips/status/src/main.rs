//! 入力待ち・決着を外周に伝える の CLI。
//!
//!   cargo run -p tip-status -- candles examples/tips/status/scenarios/<台本>.scn

fn main() -> std::process::ExitCode {
    omochabox_runtime::cli::main(candles::ENTRIES)
}
