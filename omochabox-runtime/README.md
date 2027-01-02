# omochabox-runtime

English | [日本語](https://github.com/lovelygenerator/omochabox/blob/main/omochabox-runtime/README.ja.md)

Runs rules written with [`omochabox`](https://crates.io/crates/omochabox) and builds everything around them. It contains no
rules of its own.

- `Runtime`: an adapter that runs the rules and stores the state (`ValueRuntime` by default). `Recorded` and `replay`
  reproduce a game from its commands
- Scenario scripts (`.scn`), logs (text and JSON Lines) and a CLI (`cli::main`)
- `testing::Fuzz`: checks invariants and determinism with random command sequences from fixed seeds
- `diagram::Diagram`: generates a state diagram (Mermaid) from the rules
- `sync`: the basis for online play (ordering of commands, state hashes, snapshots)

For a walkthrough, see "Five-minute tour" in the [README of the repository](https://github.com/lovelygenerator/omochabox#readme).

## License

Licensed under either of MIT or Apache-2.0, at your option.

## Repository

https://github.com/lovelygenerator/omochabox
