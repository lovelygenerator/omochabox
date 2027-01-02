# turn-vs-tick: ターン制とティック制

**やりたいこと**: 1ステップが「1ターン」なのか「1ティック(例: 毎秒30回)」なのかを、ルールの書き方で使い分けたい。

**使う機能**: `#[rule(on_step, order = N)]` / コマンドと `on_step` の役割分担 / `Runtime::step`

## 読む順

1. src/lib.rs(同じ砲台を、ターン制の `fire` とティック制の `hold_trigger` + `auto_fire` で書いている)
2. tests/steps.rs

## 試す

```sh
cargo test -p tip-turn-vs-tick
```

## ポイント

- ターン制: コマンドがその場で結果を決める。ステップは「ターンの終わり」で、時間は回数で数える。
- ティック制: コマンドは意図(引き金)を書くだけ。結果は毎ステップ `on_step` が決める。コマンドを出したタイミングによらず間隔が一定になる。
- ステップと実時間の対応(毎秒30ティックなど)はルールの外で決める。ルールは時刻を持たない。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
