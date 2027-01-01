# scenario-test: 台本と期待ログのテスト

**やりたいこと**: 挙動を台本(テキスト)で書き、ログを保存した期待値と比べて、ルールを変えたときの挙動の変化に気づきたい。

**使う機能**: `scenarios/*.scn` / `cli::Entry::render` / `Narrate` / `BLESS=1` / CLI

## 読む順

1. scenarios/basic.scn と basic.expected.txt
2. src/lib.rs・src/narration.rs・src/main.rs
3. tests/scenarios.rs

## 試す

```sh
cargo run -p tip-scenario-test -- vending examples/tips/scenario-test/scenarios/basic.scn
cargo test -p tip-scenario-test
# 期待ログを更新するとき(出力を目で確かめてから):
BLESS=1 cargo test -p tip-scenario-test --test scenarios
```

## ポイント

- 台本の書式は `<コマンド> <引数>...` / `step [N]` / `show` / `@T`(T ステップ目まで進めてから)/ `#` コメント。
- 描画の前に、台本のログで仕様の穴を見つけられる。
- 期待ログの更新は、差分を目で見てからコミットする。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
