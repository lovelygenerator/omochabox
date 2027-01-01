# narrate: 表示文言とログ形式

**やりたいこと**: イベントや状態を日本語の文言で表示したい。人が読むログと、機械が読むログの両方が欲しい。

**使う機能**: `Narrate`(`type Rules`)/ `DebugText<Rules>` / `Format::Text`・`JsonLines` / `cli::Entry`

## 読む順

1. src/lib.rs(ルール。文言は含まない)
2. src/narration.rs(`LampText` と登録表)
3. tests/narrate.rs

## 試す

```sh
cargo run -p tip-narrate -- lamp examples/tips/narrate/scenarios/lamp.scn
cargo run -p tip-narrate -- lamp examples/tips/narrate/scenarios/lamp.scn --format jsonl
cargo run -p tip-narrate -- lamp-debug examples/tips/narrate/scenarios/lamp.scn
```

## ポイント

- `Narrate` は表示側の型に実装する(ルール集合の型は別クレートにあるため、直接は実装できない)。
- 文言を書く前は `DebugText<Rules>` を登録すれば動く。
- イベントを足すと `narration.rs` の `match` がコンパイルエラーになるので、書き忘れない。
- jsonl の `value` はイベントの `Debug` 表記。日本語の文言は `text` に入る。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
