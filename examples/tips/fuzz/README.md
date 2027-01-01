# fuzz: 不変条件のテスト(Fuzz)

**やりたいこと**: 「どんな操作の並びでも、これだけは崩れない」という仕様を、固定シードのランダムな操作列で確かめたい。

**使う機能**: `omochabox_runtime::testing::Fuzz` / `Rng` / 不変条件 `check`

## 読む順

1. src/lib.rs(銀行の送金。`buggy_rules` はバグ入りの版)
2. tests/invariants.rs(`check` と `command`、バグの検出、生成漏れの検出)

## 試す

```sh
cargo test -p tip-fuzz
```

## ポイント

- `check` は仕様そのもの。`fn(&前, &後, &イベント) -> Result<(), String>`。
- 失敗するとシード・手数・操作・直前の状態・履歴が出るので、同じシードで再現できる。
- `COMMANDS` のうち一度も生成されないコマンドがあると失敗する(生成関数への足し忘れの検出)。
- 各シードを2回流して結果の一致も確かめる(→ clippy-determinism)。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
