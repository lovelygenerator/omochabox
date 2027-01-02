# omochabox

English | [日本語](https://github.com/lovelygenerator/omochabox/blob/main/omochabox/README.ja.md)

**The fun is in the rules.** omochabox is a Rust framework for writing game rules (mechanics) as pure functions, so that
you can run, test and replay them without a screen. This crate is the core: `Outcome`, `RuleSet` and the `#[rules]` macro.
It has nothing to do with rendering, input, audio or assets.

```rust
use omochabox::rules;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Counter(u32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Added(u32),
}

pub type Outcome = omochabox::Outcome<Counter, Event>;

#[rules]
pub mod rules {
    use super::*;

    /// A command: an action from outside
    #[rule(command)]
    pub fn add(state: Counter, amount: u32) -> Outcome {
        Outcome::only_event(Counter(state.0 + amount), Event::Added(amount))
    }

    /// A step rule: applied every step, in `order`
    #[rule(on_step, order = 1)]
    pub fn tick(state: Counter) -> Outcome {
        Outcome::unchanged(state)
    }
}
```

Running the rules, scenario scripts, the CLI and the test helpers are in
[`omochabox-runtime`](https://crates.io/crates/omochabox-runtime).
For a walkthrough, see "Five-minute tour" in the [README of the repository](https://github.com/lovelygenerator/omochabox#readme).

## License

Licensed under either of MIT or Apache-2.0, at your option.

## Repository

https://github.com/lovelygenerator/omochabox
