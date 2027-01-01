//! 途中の局面から台本を始める の CLI。
//!
//!   cargo run -p tip-starts -- sugoroku examples/tips/starts/scenarios/<台本>.scn

fn main() -> std::process::ExitCode {
    omochabox_runtime::cli::main(sugoroku::ENTRIES)
}
