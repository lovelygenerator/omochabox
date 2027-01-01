//! ランプの CLI。
//!
//!   cargo run -p tip-narrate -- lamp examples/tips/narrate/scenarios/lamp.scn
//!   cargo run -p tip-narrate -- lamp examples/tips/narrate/scenarios/lamp.scn --format jsonl
//!   cargo run -p tip-narrate -- lamp-debug examples/tips/narrate/scenarios/lamp.scn

fn main() -> std::process::ExitCode {
    omochabox_runtime::cli::main(lamp::ENTRIES)
}
