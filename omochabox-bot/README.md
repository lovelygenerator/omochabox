# omochabox-bot

English | [日本語](https://github.com/lovelygenerator/omochabox/blob/main/omochabox-bot/README.ja.md)

Computer opponents for games written with [`omochabox`](https://crates.io/crates/omochabox). How a bot thinks is a shared
part; how strong it is and how it likes to play are data. It depends only on the core.

- `Bot`: the shape every opponent has. It gets what its role can see and returns a command. The screen (`ask`) and the tests
  (`omochabox_runtime::testing::Seats::bot`) call the same bot
- `search`: lookahead for two players who take turns and see everything. Your game gives the legal moves, the position after a
  move, and how good a position looks
- `Skill`: strength. How far it reads, how often it slips, how picky it is
- `Npc`: an opponent: a name, a strength and a style

```rust
pub const ROSTER: &[Npc<Style>] = &[
    Npc::new("novice", Skill::new(1).slip(50).margin(20), BALANCED),
    Npc::new("expert", Skill::new(3), BALANCED),
    Npc::new("greedy", Skill::new(3), GREEDY), // the same reading, a different taste
];
```

For details, see the [reference](https://github.com/lovelygenerator/omochabox/blob/main/docs/reference/bot.md) (Japanese).

## License

Licensed under either of MIT or Apache-2.0, at your option.

## Repository

https://github.com/lovelygenerator/omochabox
