//! 自動販売機の CLI。
//!
//!   cargo run -p tip-scenario-test -- vending examples/tips/scenario-test/scenarios/basic.scn
//!   cargo run -p tip-scenario-test -- vending --commands

fn main() -> std::process::ExitCode {
    omochabox_runtime::cli::main(vending::ENTRIES)
}
