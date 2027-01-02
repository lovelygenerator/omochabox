# omochabox-kit

[English](https://github.com/lovelygenerator/omochabox/blob/main/omochabox-kit/README.md) | 日本語

[`omochabox`](https://crates.io/crates/omochabox) のルールで使い回す部品のクレートです。状態を持たない関数と小さな値型だけで、イベントは出しません。依存はコアだけです。

- `Grid<T, W, H>` / `DynGrid<T>`: 盤の格子(大きさを型で決める/値で持つ)。升の位置はゲームの型に `Coord` を実装して使い、隣り方は `Four` / `Eight` などの型で選ぶ。並びは読む順
- `streams::split::<N>(seed)`: 用途ごとに重ならない乱数の流れを N 本
- `Agenda<T, K>`: 何手目に何が起きるかの予定表(`(due, kind)` の昇順)

説明は[部品のリファレンス](https://github.com/lovelygenerator/omochabox/blob/main/docs/reference/kit.md)を見てください。

## ライセンス

MIT OR Apache-2.0 のどちらかを選んで利用できます。

## リポジトリ

https://github.com/lovelygenerator/omochabox
