//! 長いログから細かい出来事を省く の CLI。
//!
//!   cargo run -p tip-quiet -- cuckoo examples/tips/quiet/scenarios/<台本>.scn

fn main() -> std::process::ExitCode {
    omochabox_runtime::cli::main(cuckoo::ENTRIES)
}
