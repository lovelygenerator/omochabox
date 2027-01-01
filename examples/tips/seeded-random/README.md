# seeded-random: 乱数

**やりたいこと**: サイコロ・シャッフルなど、乱数をルールで使いたい。でも再現・リプレイ・同期対戦は壊したくない。

**使う機能**: 状態にシードを持つ / 外部クレートなしの xorshift / `Recorded` と `replay` / `Fuzz` の決定論チェック

## 読む順

1. src/lib.rs(`Seed`、`Dice`、`roll`)
2. tests/seed.rs

## 試す

```sh
cargo test -p tip-seeded-random
```

## ポイント

- 乱数は「状態の一部」。使うたびに更新したシードを状態に戻す。外の乱数(時刻・OS・外部クレート)は使わない。
- 台本から動かす初期状態は `Default` になる。`Default` でシードを決めておく。台本からシードを変えたいときは、`reseed` のような自作コマンドにする。
- 同じシード・同じコマンド列なら、必ず同じ出目になる。
- 自分のゲームでは、生成器を自作せず `omochabox::Rng`(xoshiro256++。`below`・`range`・`percent`・`shuffle` など。生成する列は版をまたいで変えない)を状態に持たせればよい。ここの xorshift は仕組みを見せるための例。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
