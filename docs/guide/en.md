# omochabox guide (English summary)

This is a condensed English version of the [Japanese guide](README.md). It covers the ideas and the main APIs on one page.
The Japanese guide has 17 chapters and 5 tutorials, and it explains the reasons and the trade-offs in more depth.
For every option and format, see the [reference](../reference/README.md) (Japanese) and the rustdoc.

Contents: [1. The idea](#1-the-idea) · [2. Writing rules](#2-writing-rules) · [3. Time](#3-time) ·
[4. Progress and endings](#4-progress-and-endings) · [5. Hidden information](#5-hidden-information) ·
[6. Determinism](#6-determinism) · [7. Scenario scripts and logs](#7-scenario-scripts-and-logs) ·
[8. Tests](#8-tests) · [9. Playtest bots and metrics](#9-playtest-bots-and-metrics) ·
[10. Runtime, rendering and online](#10-runtime-rendering-and-online) · [11. Working with AI](#11-working-with-ai) ·
[12. Where to go next](#12-where-to-go-next)

## 1. The idea

**The fun is in the rules.** omochabox splits a game into three parts:

| Part | What it is | In omochabox |
|---|---|---|
| Rules (mechanics) | what you can do, what happens, how it ends | **you write this**: pure functions inside `#[rules]` |
| Runtime | runs the rules and stores the state | provided (`Runtime`), and swappable |
| Input, output, rendering | screen, input, audio, assets | left to existing libraries. The repository only has examples |

You check the rules with **text logs before you draw anything**. In the first version of the RTS example
(`examples/game/rts/skirmish`), the log of a scenario script showed that units walked past enemies that were in sight:
there was no targeting rule. The bug was visible in the log, so there was nothing to untangle between rendering,
input and rules.

The workflow:

1. Write the rules (state, commands, step rules, events)
2. Write a scenario script, run it and read the log. Fix the rules when something looks wrong
3. Check invariants with random command sequences, and freeze the script logs as expected logs
4. Let bots play hundreds of games and look at the distribution of results
5. Add a screen last, without changing the rules

Every rule has the same shape:

```rust
fn rule(state, args...) -> Outcome { new_state, events }
```

- **The state is one value.** The whole game (board, pieces, scores, random generator) lives in one struct. No ECS
- **Rules are pure functions.** They take the state by value and return the new state. No clock, files or network
- **Events say what happened** (hopped, died, won the auction). Rules don't decide wording or sound effects

With this shape the same machinery gives you replay (same commands, same result), tests (no screen, no mocks),
measurement (fast bot runs), swappable presentation (CLI, Macroquad, Bevy, Godot) and lockstep networking.

omochabox does **not** provide a rendering engine, physics or an ECS, and it does not judge whether a design is good:
it measures, and you decide.

## 2. Writing rules

A rule crate depends only on `omochabox`. Put the rules in an inline module with `#[omochabox::rules]`:

```rust
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bomb {
    pub fuse: Option<u32>,
    pub exploded: bool,
}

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

    /// A command: an action from outside.
    #[rule(command)]
    pub fn light(state: Bomb, fuse: u32) -> Outcome {
        if state.exploded || state.fuse.is_some() || fuse == 0 {
            return Outcome::only_event(state, Event::Ignored);
        }
        Outcome::only_event(Bomb { fuse: Some(fuse), ..state }, Event::Lit { fuse })
    }

    /// A step rule: applied every step, in `order`.
    #[rule(on_step, order = 1)]
    pub fn burn(state: Bomb) -> Outcome {
        match state.fuse {
            Some(1) => Outcome::only_event(Bomb { fuse: None, exploded: true }, Event::Exploded),
            Some(n) => Outcome::only_event(Bomb { fuse: Some(n - 1), ..state }, Event::Burning { left: n - 1 }),
            None => Outcome::unchanged(state),
        }
    }
}
```

The macro generates the `Command` enum (`Command::Light { fuse }`), the rule set type `Rules`
(an implementation of `omochabox::RuleSet`: `handle`, `step`, `parse_line`, `format_command`, `COMMANDS`, `ON_STEP`)
and the one-line text form used by scripts and networking (`light 3`). A signature that breaks the conventions
(references, `self`, generics, async) is a compile error.

- **Arguments** are passed by value and must implement `FromStr` and `Display` (they round-trip through text).
  For enums use `#[derive(omochabox::Arg)]`: it generates both, plus `Debug` with the same snake_case names and `ALL`.
  Numbered ids such as `u3` are a tuple struct with `#[arg(prefix = "u")]`. Strings with spaces are quoted (`"…"`)
- **Rejected actions** return an `Ignored`-style event with a reason. Don't drop them silently.
  Keep the "is this allowed?" check in a public function of the game, so bots and screens can reuse it
- **Staging commands** (`#[rule(command, staging)]`) build positions for scripts and tests.
  They are excluded from coverage checks
- **Composing rules**: `Outcome::then(rule)` applies another `S -> Outcome<S, E>` and appends its events.
  To lift a part's result (a field, or a nested rule set) into the whole, wrap its events with `map_events`
  and put its state back with `map_state`
- **Design guidelines**: keep one value for the state; put decisions that span several units in methods of the
  aggregate; use meaningful newtypes instead of raw integers; keep data (definitions) apart from rules;
  events carry only what happened (read display context from the state with `Narrate::event_in`)

## 3. Time

A step is one turn in a turn-based game and one tick in a real-time game. Pick one of four models:

| Model | Steps | Example (tutorial) |
|---|---|---|
| Turn-based | one step per turn, often waiting for input | 2. hidden-number duel, 3. sealed-bid auction |
| Action-driven | no steps: one command advances until the next input | 4. small RPG (outside battles) |
| Tick-based | one step per tick, input at any time | 1. frog crossing |
| Tick-based with waiting | ticks, but time stops while a choice is pending | a survivors-style game that pauses for upgrade choices |

- `#[rule(step_when)] fn(&State) -> bool` stops the step rules while it is false (setup, menus, after the end).
  Rules marked `always` run regardless. Don't repeat the same `if` in every rule
- `#[rule(clock)] fn(&State) -> Option<u64>` gives the in-game time. Logs then show it in the header, and scripts can
  `step until clock T max N`. `@T` in a script always counts outer steps

## 4. Progress and endings

Declare `#[rule(status)] fn(&State) -> omochabox::Status` so the outside world knows where the game is:

```rust
Status::Running
Status::awaiting_from(["p2", "p3"])                          // waiting for these roles
Status::finished("clear").attr("stars", 2).ranked([["p1"], ["p2", "p3"]])
```

- The result label is a **short, stable kind** (`clear`, `gameover`, `blue_win`, `draw`). Put numbers in attributes,
  not in the label, because labels are counted
- Scripts can then use `advance` and `step until finished|awaiting max N`, and `Fuzz::stop_on_finished` ends runs early

## 5. Hidden information

Who sees what is part of the rules. Implement `omochabox::Visibility` on the rule set type:

- `type Role` (spectator, seats…; the referee is not a role) and `roles(state)`
- `event_scope(event)` returns `Scope::All`, `Scope::Only(role)` or `Scope::Redacted { full, others }`.
  Hidden values are part of the event type (`card: Option<Card>`, `None` for others)
- `command_scope(command)` (by default staging commands are referee-only)

By convention a game also has `view(state, Option<Role>) -> View` (`None` is the referee).
`--as p2` (or `#!as p2` in a script) shows the log as that role sees it.
Implement `omochabox::Observe` (`type View`, `view(state, role)`, `may_issue(command, role)`) to go further:
`testing::Seats` seats `RolePolicy` bots that receive **only their role's view and the events that role saw**,
and `net::Host` keeps the only full state and sends each client its own view and events (`net::Client`).
Lockstep networking (`net::Lockstep`) cannot hide anything: every peer has the full state.

## 6. Determinism

Same state + same commands = same result. Rules use integers, a seeded generator stored in the state
(`omochabox::Rng`, xoshiro256++, stable across versions) and simultaneous resolution
(decide everyone's action from the state at the start of the step, then apply).
Rules must not use `HashMap`/`HashSet`, the clock or floating point: each example's `clippy.toml` and
`#![deny(clippy::float_arithmetic)]` catch them, and `Fuzz` runs every seed twice and compares the results.
`sync::state_hash` / `first_desync` find the first tick where two runs differ.

## 7. Scenario scripts and logs

A script is one action per line:

```text
#!as p1                # header: whose view (also #!from, #!format, #!quiet)
start 3
@10 hop up             # advance to step 10, then hop
@+5                    # advance 5 more steps
repeat 3 bid p1 10
step until finished max 500
show
```

`repeat`, `def`/`call` and `@+N` expand into a flat list when the script is read (`--expand` prints it).
Scripts deliberately have no variables or `if`: they are a record of inputs, not a second language.

Run them with the CLI that every game gets from one line (`cli::main(&[Entry::new::<MyText>("name")])`):

```sh
cargo run -p tutorial-frog -- frog examples/tutorial/01-frog/scenarios/road.scn            # text for people
cargo run -p tutorial-frog -- frog examples/tutorial/01-frog/scenarios/road.scn --format jsonl   # for AI and tools
cargo run -p tutorial-frog -- frog --commands --format jsonl                                # describe the rule set
```

- `text` is for people (repeated lines are folded), `brief` drops actions that produced nothing,
  `jsonl` has one JSON record per line with the event values. Fields may be added during 0.x: ignore unknown fields
- Wording lives outside the rules, in a type that implements `Narrate` (`event`, `state`, `minor` for details that
  `#!quiet` hides). `DebugText<Rules>` prints `Debug` output until you write the wording

## 8. Tests

- **Unit tests** call rule functions directly: build a state, call, compare. No screen, no mocks
- **Invariants with `Fuzz`**: random command sequences from fixed seeds. On failure it prints the seed, the history
  and a shrunk script that still reproduces the failure. It also checks determinism, that every command can be
  generated, and that each command round-trips through its text form

```rust
Fuzz::<Rules>::new()
    .seeds(1..=200)
    .steps(50)
    .command(|rng, _| Command::Light { fuse: rng.below(4) as u32 })
    .check(|before, after, events| if after.exploded && after.fuse.is_some() {
        Err("exploded but the fuse is still burning".into())
    } else {
        Ok(())
    })
    .run();
```

- **Snapshots**: `testing::assert_snapshots` runs every `*.scn` in a directory and compares the log with
  `*.expected.txt`. Update with `BLESS=1` **only after reading the new output**. The frame of the log is always in
  English here; elsewhere `OMOCHABOX_LANG=ja` makes it Japanese
- **Coverage**: `testing::Coverage` adds up `Fuzz` runs, scripts and hand-written events, then checks that every
  command, every event kind (`assert_events`), chosen labels (such as each `Ignored` reason) and every result appeared.
  Keep it in one test file
- **Hand-written tests**: `testing::Driver` (`command`, `step`, `line`, `check`) and `Outcome::collect_into`

## 9. Playtest bots and metrics

A bot is a `testing::Policy`: it looks at the state and returns the next command (or `None` to advance a step).
`Fixed::new([start]).then(bot)` runs fixed opening commands, then the bot. `Lookahead` lets a bot try moves on a copy;
`Lookahead::reseeded` (with `omochabox::Reseed`) hides the future of the random generator from it.

Metrics are plain counts. **What counts as "good" is your call.**

| Question | Tool |
|---|---|
| How do games end, and how long do they take? | `Tally::of(&runs)` (labels, plus min/median/max/mean of attributes) |
| Do leads change hands? Are games close? | `Fuzz::trace` + `Tally::swings` / `Swing` (comebacks, last lead change, close-game share) |
| How many real choices does a player have? | `Fuzz::options` / `Fuzz::ignored` + `Choices` (command usage, rejected-action rate, one-option share) |
| How much of the game space do bots reach? | `Fuzz::reach` + `Reach` (distinct states, and whether new ones still appear) |
| Is a strategy dominant? Is there a first-player advantage? | `Matchup` (two sides), `Seating` (three or more seats: win rate per strategy and per seat) |
| Many seeds take too long | `testing::parallel(seeds, threads, \|seeds\| Fuzz::…seeds(seeds)…run())`: same results as one thread |

`FuzzRun::scenario` turns an interesting run into a script you can keep.

## 10. Runtime, rendering and online

- `Runtime` runs rules and stores the state: `ValueRuntime` (the default), `Recorded` + `replay` (record and replay
  commands). Scripts, the CLI and screens use only `Runtime`
- **Rendering**: the runtime owns the state; a screen reads the state and events and draws. Input becomes commands.
  The tutorials and three examples have a Macroquad `view/`: fixed 30 Hz ticks, interpolation between ticks,
  effects driven by events. The rule crate does not change for the screen
- **Bevy**: `omochabox-bevy` (not on crates.io) keeps the state in a `Sim` resource, takes `SubmitCommand` messages,
  steps in `FixedUpdate` and sends `RuleEvent` messages. Your `Project` builds ECS copies; the ECS never writes the state
- **Godot**: `omochabox-godot` (not on crates.io) wraps the runtime in a `Host` for GDExtension; scenes and GDScript draw,
  the rules stay in Rust. Checked on Linux only
- **yomi**: `omochabox-yomi` (not on crates.io) lets you write rule bodies, or a whole small game (`*.rule.yomi`), in
  the yomi scripting language. It is for prototyping and much slower than Rust rules
- **Online**: `net::Lockstep` advances only when every peer's commands for the turn have arrived. `sync::CommandQueue`
  orders same-tick commands by (player, send order), state hashes detect desyncs, `Snapshot` lets players join late, `sync::Rollback` re-simulates from a snapshot when a command arrives late,
  `Wire` serializes values as one text line, and `delta` sends state differences. `net::Host` is the
  server-authoritative alternative that sends each role only its view. No resend or authentication

## 11. Working with AI

The intended loop is one decision maker with an AI assistant:

1. Copy the template [`docs/templates/GAME_CLAUDE.md`](../templates/GAME_CLAUDE.md) into your game repository
2. Have the AI write a design document from [`GAME_SPEC.md`](../templates/GAME_SPEC.md), then the rules, tests and
   scripts from that document only
3. You read the specification and the logs; the AI reads `jsonl` logs, `--commands --format jsonl` and `--expand`
4. Measure with bots, look at the numbers, change the rules, repeat

`omochabox-cli` (`cargo install omochabox-cli`, then `cargo omochabox`) is a catalog of mechanics. Each entry states
its rules in sentences and maps its terms to identifiers, so you and the AI use the same words for the game.
`new my-game` creates a workspace laid out like the AI-instructions template (rules, sim, scenarios, `CLAUDE.md`,
`SPEC.md`), `pattern search` / `pattern show --json` find entries, `pattern apply` generates a rules module, an invariant test and a
script once from a template (in a `new` workspace it also registers the module and the CLI entry), and `annotate notes.md --glossary SPEC.md` links the terms in a document and appends their
definitions. See the [catalog reference](../reference/catalog.md) (Japanese).

## 12. Where to go next

| You want to | Read (Japanese) |
|---|---|
| Learn by building | [Tutorials](02-tutorial.md): frog crossing (1 player, ticks), hidden-number duel (2 players), sealed-bid auction (3–5 players), small RPG with scenes, real-time territory game with lockstep |
| Find a recipe | [examples/tips](../../examples/tips/README.md): one small crate per task |
| Look up formats and APIs | [Reference](../reference/README.md) and the rustdoc (the crate-level docs have an English summary) |
| See complete games | `examples/game/`: an RTS (`rts/skirmish`), board games (`boardgame/frontier`, `boardgame/reversi`, `boardgame/chess`, `boardgame/shogi`, `boardgame/gomoku`), a roguelike (`roguelike/delve`) |

The chapters of the Japanese guide map to this page as follows: 1 → §1, 2 → tutorials, 3 and 14 → §2, 4 → §3, 5 → §4,
6 → §5, 7 → §6, 8 and 9 → §7, 10 → §8, 11 → §9, 12 and 13 → §10, 15 → §7 (stable names) and §4 (labels), 16 → §11,
17 (FAQ) → not summarized.
