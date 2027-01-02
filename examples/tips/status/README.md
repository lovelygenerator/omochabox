# status: 入力待ち・決着を外周に伝える

**やりたいこと**: 入力待ち・決着をテストや台本で扱いたい(`advance` で決着まで進める・結果を数える)。

**使う機能**: `#[rule(status)]`・`Status::awaiting` / `Running` / `finished(..).attr(..)`・台本の `advance`・`Fuzz::stop_on_finished`・`Coverage::assert_results`・`Tally`

## 読む順

1. src/lib.rs(`status` の関数。局面ごとに入力待ち・進行中・決着を返す)
2. scenarios/burned.scn(`advance` で決着まで進める)
3. tests/status.rs(遊び手を流し、結果のラベルと属性を数える)

## 試す

```sh
cargo run -p tip-status -- candles examples/tips/status/scenarios/clear.scn
cargo test -p tip-status -- --nocapture
```

## ポイント

- 結果のラベルは短い種類だけ(`clear` / `burned`)。数は属性(`attr`)に添える。ラベルに数を詰めると、数えるときに文字列を解析することになる。
- `#[rule(status)]` を宣言しないルール集合で `advance` / `step until …` を書くと、台本の読み込みでエラーになる。
- 待っている役割が分かるなら `Status::awaiting_from(["p2"])` で名前を渡す(→ [roles](../roles))。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
