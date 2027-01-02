# omochabox-kit

English | [日本語](https://github.com/lovelygenerator/omochabox/blob/main/omochabox-kit/README.ja.md)

Parts to reuse in rules written with [`omochabox`](https://crates.io/crates/omochabox): only stateless functions and small
value types that emit no events. It depends only on the core.

- `Grid<T, W, H>` / `DynGrid<T>`: a board whose size is fixed by its type, or held as a value. Implement `Coord` for the
  position type of your game, and choose what counts as adjacent with a type such as `Four` or `Eight`. Cells are in
  reading order
- `streams::split::<N>(seed)`: N streams of random numbers that do not overlap, one per purpose
- `Agenda<T, K>`: a schedule of what happens at which move (in ascending order of `(due, kind)`)

For details, see the [reference](https://github.com/lovelygenerator/omochabox/blob/main/docs/reference/kit.md) (Japanese).

## License

Licensed under either of MIT or Apache-2.0, at your option.

## Repository

https://github.com/lovelygenerator/omochabox
