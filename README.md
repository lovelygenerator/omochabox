# omochabox

English | [日本語](README.ja.md)

**The fun is in the rules.** omochabox is a Rust framework for writing the rules (mechanics) of a game as pure functions, so
that you can run, test and replay them without a screen. (*Omochabako* is Japanese for "toy box".)

**▶ [Try it in your browser (playground)](https://lovelygenerator.github.io/omochabox/)**: play twelve sample games, edit
their scripts and read the logs, with nothing to install. You can also rewrite the rules of the frog crossing and of the bomb
from the "Five-minute tour" on the spot, or write your own rules from scratch under "New game".

- **Write only the rules**: declare rules with `#[rules]`, free of rendering, input, audio and assets
- **The rest is built for you**: applying commands, advancing steps (turns or ticks), running scripts, a CLI and logs
- **Check in text before you draw**: run a script, read the log (text for people, JSON Lines for AI and tools), then lock the
  behavior down with snapshots and invariant tests
- **Measure the play**: let bots play many seeds and count win rates, comebacks and close games, the breadth of choice and
  the states they reach. What counts as good is up to you
- **Deterministic**: the same commands always give the same result, so recording the commands is enough to replay a game
- **Swappable runtime**: an adapter (`Runtime`) runs the rules and stores the state. Bridges to rendering engines and ECS
  plug in here

> Status: 0.x, early development. During 0.x, the API may change in releases that raise the minor version.
> The minimum supported Rust version is 1.75 (for the six published crates only, not for `examples/`).

| Crate | Role |
|---|---|
| `omochabox` | The core: `Outcome`, `RuleSet`, `#[rules]`. A crate of rules depends only on this |
| `omochabox-macros` | The implementation of `#[rules]` (used through `omochabox`) |
| `omochabox-runtime` | Runs the rules and stores the state (`Runtime`); scripts, logs, CLI, test helpers and networking |
| `omochabox-kit` | Optional parts to reuse in rules: a board (`Grid`), random streams, an agenda. Depends only on the core |
| `omochabox-bot` | Optional computer opponents: lookahead, with strength and style as data. Depends only on the core |
| `omochabox-cli` | A catalog of mechanics (`cargo omochabox`): rules in words, terms, search, scaffolding and term links in documents. No dependencies. The contents of the catalog are in Japanese |

The repository also has these integrations. They are not on crates.io, and they need a newer Rust than the core (1.94 or 1.95).
Their documents are in Japanese.

| Integration | Role |
|---|---|
| [`omochabox-bevy`](omochabox-bevy) | A bridge that runs rules inside Bevy |
| [`omochabox-godot`](omochabox-godot) | A bridge that runs rules inside Godot (GDExtension, with the screen in GDScript; checked on Linux only) |
| [`omochabox-yomi`](omochabox-yomi) | Lets you write the bodies of rules, or a whole small game, in the scripting language yomi (for prototyping; much slower than Rust) |

The samples are in [examples/](examples/README.md): small recipes by task (`tips/`), the five tutorials of the guide
(`tutorial/`) and games by genre (`game/`). Their comments and log wording are in Japanese.

## Five-minute tour

### 0. Run a sample

To run one on your machine (or try the [playground](https://lovelygenerator.github.io/omochabox/) in your browser):

```sh
# Run a script of the frog crossing (the first tutorial) and read its log
cargo run -p tutorial-frog -- frog examples/tutorial/01-frog/scenarios/road.scn
# Play the same game on a screen (Macroquad). Not one line of the rules crate was changed for it
cargo run -p tutorial-frog-view
# The same log as JSON Lines, for AI and tools
cargo run -p tutorial-frog -- frog examples/tutorial/01-frog/scenarios/road.scn --format jsonl
# Every test: unit tests, invariants under random commands, snapshots
cargo test
```

### 1. Write the rules

Our subject is a bomb with a fuse. (The finished version is [examples/tips/minimal](examples/tips/minimal), with its wording in
Japanese.) Create a new crate named `bomb` and add `omochabox` and `omochabox-runtime` as dependencies.

```toml
[dependencies]
omochabox = "0.2"
omochabox-runtime = "0.2"
```

A rule is a pure function. It takes the state by value and returns the new state and what happened (events).
`#[rule(command)]` marks an action from outside, and `#[rule(on_step, order = N)]` a rule applied every step, in order.

```rust
// src/lib.rs
/// The state of the bomb. `fuse` is the number of steps left on the fuse (None = not lit).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bomb {
    pub fuse: Option<u32>,
    pub exploded: bool,
}

/// What happened. It does not decide how to show it or which sound to play.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Lit { fuse: u32 },
    Burning { left: u32 },
    Exploded,
    Ignored,
}

pub type Outcome = omochabox::Outcome<Bomb, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// Lights the fuse (a command).
    #[rule(command)]
    pub fn light(state: Bomb, fuse: u32) -> Outcome {
        if state.exploded || state.fuse.is_some() || fuse == 0 {
            return Outcome::only_event(state, Event::Ignored);
        }
        Outcome::only_event(
            Bomb {
                fuse: Some(fuse),
                ..state
            },
            Event::Lit { fuse },
        )
    }

    /// The fuse burns down by one every step.
    #[rule(on_step, order = 1)]
    pub fn burn(state: Bomb) -> Outcome {
        match state.fuse {
            Some(1) => Outcome::only_event(
                Bomb {
                    fuse: None,
                    exploded: true,
                },
                Event::Exploded,
            ),
            Some(n) => Outcome::only_event(
                Bomb {
                    fuse: Some(n - 1),
                    ..state
                },
                Event::Burning { left: n - 1 },
            ),
            None => Outcome::unchanged(state),
        }
    }
}
```

`#[rules]` generates `Command` (an enum) and the type of the rule set, `Rules` (an implementation of `RuleSet`, with
`Rules::handle`, `Rules::parse_line` and so on). A signature that breaks the conventions is a compile error.

### 2. Run it with a script

Write the wording outside the rules and register it with the CLI.

```rust
// src/main.rs
use bomb::{Bomb, Event};
use omochabox_runtime::{cli, Narrate};

/// The wording lives outside the rules.
struct BombText;

impl Narrate for BombText {
    type Rules = bomb::rules::Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Lit { fuse } => format!("the fuse is lit ({fuse} left)"),
            Event::Burning { left } => format!("fizz... {left} left"),
            Event::Exploded => "BOOM!".to_string(),
            Event::Ignored => "nothing happens".to_string(),
        }
    }

    fn state(state: &Bomb) -> Vec<String> {
        vec![format!("{state:?}")]
    }
}

fn main() -> std::process::ExitCode {
    cli::main(&[cli::Entry::new::<BombText>("bomb")])
}
```

A script is a text file that lists commands and steps.

```text
light 3      # light it
step 2
show
light 5      # it cannot be lit again while it burns
step
step
```

```sh
cargo run -- bomb bomb.scn
```

```text
[t   0] > light 3  (line 1)
         ・the fuse is lit (3 left)
[t   1]
         ・fizz... 2 left
[t   2]
         ・fizz... 1 left
[t   2] > show  (line 3)
         → Bomb { fuse: Some(1), exploded: false }
[t   2] > light 5  (line 4)
         ・nothing happens
[t   3]
         ・BOOM!
```

A step where nothing happened (the last `step`) does not even print its header.

With `--format jsonl` you get one record per line, for AI and tools (fields may be added during 0.x; see the
[reference](docs/reference/log.md), in Japanese).

### 3. Test it

Write the invariant (that is, the specification) as one function and run it against random commands from fixed seeds. If it
breaks, the test fails with the seed, the operation, the history and a shrunk script that reproduces it. Each seed runs twice,
so a loss of determinism (such as depending on the iteration order of a `HashMap` or on the clock) fails here too.

```rust
// tests/invariants.rs
use bomb::{rules::Command, rules::Rules, Bomb, Event};
use omochabox_runtime::testing::Fuzz;

/// The invariant (the specification). Returns the reason if it is broken.
fn check(before: &Bomb, after: &Bomb, events: &[Event]) -> Result<(), String> {
    if before.exploded && after != before {
        return Err("the state changed after the explosion".into());
    }
    if after.exploded && after.fuse.is_some() {
        return Err("exploded, but there is still a fuse".into());
    }
    if events.contains(&Event::Exploded) != (!before.exploded && after.exploded) {
        return Err("the Exploded event does not match the state".into());
    }
    Ok(())
}

#[test]
fn the_invariant_holds_for_random_commands() {
    Fuzz::<Rules>::new()
        .seeds(1..=200)
        .steps(50)
        .command(|rng, _| Command::Light {
            fuse: rng.below(4) as u32,
        })
        .check(check)
        .run();
}
```

```sh
cargo test
```

That is one full round: write the rules, run them, test them.

## What to read next

| You want to | Read |
|---|---|
| Learn the ideas and the main APIs | [Guide, condensed in English](docs/guide/en.md) |
| Look up an API | The rustdoc: [omochabox](https://docs.rs/omochabox), [omochabox-runtime](https://docs.rs/omochabox-runtime), [omochabox-kit](https://docs.rs/omochabox-kit) |
| Learn by building | [Tutorials](docs/guide/02-tutorial.md) (Japanese): one player, two players, three or more, an RPG with scenes, and a real-time game for two |
| Find a recipe | [examples/tips](examples/tips/README.md) (Japanese): 24 small crates, such as waiting for input, hidden information, bots and metrics |
| Look up formats and conventions | [Reference](docs/reference/README.md) (Japanese): declaring rules, scripts, logs, the CLI, test helpers, the runtime |
| Build your own game with AI | [Guide, section 11](docs/guide/en.md#11-working-with-ai) and the template [GAME_CLAUDE.md](docs/templates/GAME_CLAUDE.md) (Japanese) |

## Demo: finding a hole in the design from text, before drawing

The first version of the small RTS sample (`examples/game/rts/skirmish`) had no targeting: units passed each other just out of
range, and only one pair in the middle ever fought. We noticed it in the log of a script, before there was any screen.

This is the script after targeting was added (`scenarios/battle.scn`), played back on a screen without changing one line of the
rules. It shows tick 60: squares are infantry, triangles archers and circles cavalry; thin lines show where units are heading,
and green bars are health. On the screen you can also command the red side yourself against a bot.

```sh
cargo run -p game-rts-skirmish-view                                                  # play
cargo run -p game-rts-skirmish-view -- examples/game/rts/skirmish/scenarios/battle.scn  # play back the script
```

![skirmish at tick 60](docs/img/skirmish-battle.png)

## Documentation

This README, the [condensed guide](docs/guide/en.md), the rustdoc and the messages of the tools are in English. (Set the
environment variable `OMOCHABOX_LANG=ja` for messages in Japanese.) The rest is in Japanese:

- [docs/guide/](docs/guide/README.md): the guide (ideas, five tutorials, how to write, check and connect rules, design advice)
- [docs/reference/](docs/reference/README.md): the reference (declaring rules, scripts, logs, CLI, test helpers, runtime)
- [docs/spec.md](docs/spec.md): an overview of the specification (goals, terms, structure)
- [docs/templates/GAME_CLAUDE.md](docs/templates/GAME_CLAUDE.md): a template of AI instructions for the repository of your game

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in
the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
