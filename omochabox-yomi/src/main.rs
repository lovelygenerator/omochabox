//! `*.rule.yomi` を動かすコマンド。中身は `omochabox_yomi::rule::cli`。

fn main() -> std::process::ExitCode {
    omochabox_yomi::rule::cli::main()
}
