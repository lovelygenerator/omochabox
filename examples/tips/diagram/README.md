# diagram: 状態遷移図

**やりたいこと**: ルールから状態遷移図(Mermaid)を自動で作り、図をテストの期待値にして古くならないようにしたい。

**使う機能**: `omochabox_runtime::diagram::Diagram` / `label` / `self_loops` / `max_states`

## 読む順

1. src/lib.rs
2. tests/diagram.rs と gate.mmd

## 試す

```sh
cargo test -p tip-diagram
# 図を更新するとき:
BLESS=1 cargo test -p tip-diagram
```

## ポイント

- 初期状態と「試すコマンド候補」から、到達できる状態を総当たりする。候補はルールから自動では決められないので、自分で渡す。
- 状態の同一性は `label` の文字列(既定は `Debug`)。状態が多いゲームは `label` で畳む。200状態で打ち切る(`max_states` で変えられる)。
- 三目並べのように状態が多い題材には向かない。小さな状態機械向き。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
