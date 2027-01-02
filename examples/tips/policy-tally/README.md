# policy-tally: 遊び手を書いて結果を数える

**やりたいこと**: 自動で遊ぶプログラム(遊び手)に何百回も遊ばせ、結果の分布を見たい。

**使う機能**: `testing::Policy`・`Fixed::then`・`Fuzz::policy` / `no_steps` / `stop_on_finished`・`Tally::of` / `of_by` / `label_with`・`FuzzRun::scenario`

## 読む順

1. src/lib.rs(サイコロを振るかやめるかの小さなルール。決着に属性 `total`)
2. tests/tally.rs(遊び手 `StopAt` と、やめる合計ごとの分布)

## 試す

```sh
cargo test -p tip-policy-tally -- --nocapture
```

## ポイント

- 遊び手は `None` を返すと1ステップ進む(行動駆動の `no_steps` では、そのシードを終える)。
- 乱数は渡された `Rng` だけから引く。自前の乱数を使うと `Fuzz` の二度流しが一致しない。
- `Tally` は数えるところまで。どの遊び方が良いかは、数えた人が決める。
- 気になった1回は `FuzzRun::scenario` で台本にして残せる。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
