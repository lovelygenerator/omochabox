# omochabox-macros

English | [日本語](https://github.com/lovelygenerator/omochabox/blob/main/omochabox-macros/README.ja.md)

The implementation of `#[rules]`, the macro that declares the rules of [`omochabox`](https://crates.io/crates/omochabox).
Do not use it directly; use it through the `omochabox` crate (`omochabox::rules`).

From the functions marked `#[rule(command)]` or `#[rule(on_step, order = N)]` in a module with `#[rules]`, it generates
`Command` (an enum), `handle`, `COMMANDS`, `ON_STEP`, `parse_command`, `format_command` and `Rules`.
A signature that breaks the conventions is a compile error.

For how to use it, see the [README of the repository](https://github.com/lovelygenerator/omochabox#readme).

## License

Licensed under either of MIT or Apache-2.0, at your option.

## Repository

https://github.com/lovelygenerator/omochabox
