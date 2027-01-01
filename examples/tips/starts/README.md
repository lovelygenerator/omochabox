# starts: 途中の局面から台本を始める

**やりたいこと**: ゴールの手前・ボス戦の直前など、途中の局面から台本を始めたい。

**使う機能**: `omochabox_runtime::Starts`・`Entry::starts`・台本の `#!from`・CLI の `--from`・`Coverage::starts`

## 読む順

1. src/lib.rs(開始局面を作る関数 `Board::near_goal`)
2. src/narration.rs(`Starts` の実装と、`.starts::<表示の型>()` での登録)
3. scenarios/near_goal.scn(`#!from near_goal`)

## 試す

```sh
cargo run -p tip-starts -- sugoroku examples/tips/starts/scenarios/near_goal.scn
cargo test -p tip-starts
```

## ポイント

- 局面はゲーム側の関数で作る。状態を保存したファイルは要らない。同じ名前からは毎回同じ局面になるので、期待ログを固定できる。
- 台本の `#!from` と CLI の `--from` が違うとエラー。
- 局面づくりのためだけのコマンドを足すなら、仕込みのコマンド(`staging`。→ [coverage](../coverage))も使える。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
