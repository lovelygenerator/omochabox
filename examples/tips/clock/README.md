# clock: ゲームの中の時刻で台本を書く

**やりたいこと**: ステップ数ではなく、ゲームの中の時刻(分・日・ターン)でログを読み、台本を書きたい。

**使う機能**: `#[rule(clock)]`・台本の `step until clock T max N`・`Narrate::STEP`

## 読む順

1. src/lib.rs(`clock` の関数。のぞくと時刻とステップ数の関係が変わる)
2. scenarios/bake.scn(`step until clock 30 max 20`)
3. tests/clock.rs(時刻とステップ数の違い)

## 試す

```sh
cargo run -p tip-clock -- oven examples/tips/clock/scenarios/bake.scn
cargo run -p tip-clock -- oven examples/tips/clock/scenarios/bake.scn --format jsonl  # clock が付く
```

## ポイント

- 時計を宣言すると、ログの見出しが時刻になり、jsonl に `clock` が付く。
- 台本の `@T` は外周のステップ数のまま。時刻で止めたいときは `step until clock T max N`(`#[rule(status)]` も要る)。
- `step until clock` は入力待ちでも止まる(時計の止まる入力待ちで空回りしないため)。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
