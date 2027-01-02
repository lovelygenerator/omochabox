# omochabox-cli

English | [日本語](https://github.com/lovelygenerator/omochabox/blob/main/omochabox-cli/README.ja.md)

A **catalog** of game mechanics for [omochabox](https://crates.io/crates/omochabox) (`cargo omochabox`). It has no
dependencies (only the standard library).

> The output of the CLI is in English (or in Japanese with `OMOCHABOX_LANG=ja`), but the contents of the catalog (rules, terms) and the files it generates are in
> Japanese for now.

The aim is to put rules into words, so that you and your AI assistant mean the same thing. Each entry has:

- **Rules**: what happens, in plain sentences
- **Terms**: names and aliases, and the identifiers they map to in code (such as `State::cooldown`)
- The features it uses, tags for its purpose, where to find samples, and the parameters if it is a scaffold

## Install

```sh
cargo install omochabox-cli
```

## Usage

```sh
cargo omochabox new my-game                     # create a game workspace (rules, sim, scripts, CLAUDE.md, SPEC.md)
cd my-game
cargo omochabox pattern list                    # list the catalog (--json for AI and tools)
cargo omochabox pattern search cooldown         # search by purpose, name or term
cargo omochabox pattern show cooldown           # rules, terms, features, samples and scaffold parameters
cargo omochabox pattern apply cooldown --name turret --param cooldown=5
                                                # generate rules, a test and a script, once
cargo omochabox terms --glossary SPEC.md        # the glossary (the catalog and the tables in your documents)
cargo omochabox annotate notes.md design.md --glossary SPEC.md --write
                                                # link terms in documents and add a glossary section at the end
```

- In a workspace made with `new`, `pattern apply` puts the rules in `rules/` and the script in `scenarios/<name>/`, and adds
  one line each to `rules/src/lib.rs` (`pub mod`) and to the CLI entries in `sim/src/lib.rs`. You can run it right away with
  `cargo run -p my_game_sim -- turret scenarios/turret/turret.scn`
- `pattern apply` never overwrites existing files. Once generated, the code is yours and is not regenerated
- `annotate` does not touch code blocks, inline code, headings or existing links. Running it again gives the same result
- `--glossary` reads the glossary tables of your documents, so that the terms of your own game are linked too. The header of
  a table must be `| 用語 | 識別子 | 説明 |` (term, identifier, meaning)

It also works as a library (`omochabox_cli::search`, `Glossary`, `scaffold::generate`). For details, see the
[reference of the catalog](https://github.com/lovelygenerator/omochabox/blob/main/docs/reference/catalog.md) (Japanese).

## License

Licensed under either of MIT or Apache-2.0, at your option.

## Repository

https://github.com/lovelygenerator/omochabox
