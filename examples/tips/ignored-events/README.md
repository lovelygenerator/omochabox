# ignored-events: 無効な操作のログ

**やりたいこと**: 局面に合わない操作(開いている扉をもう一度開ける、など)を黙って無視せず、ログに残したい。

**使う機能**: `Outcome::only_event` で `Ignored` を返す / `Fuzz` の `check` で「黙った無視」を検出

## 読む順

1. src/lib.rs(`Reason`、`Event::Ignored`)
2. tests/ignored.rs(状態が変わらないなら必ず `Ignored` が付く、を不変条件にしている)

## 試す

```sh
cargo test -p tip-ignored-events
```

## ポイント

- 「状態が変わらなかった」だけでは、台本のログには何も出ない。理由つきのイベントで返す。
- `Ignored` は状態を変えない。表示するかどうかは表示側(`Narrate`)が決める。
- 不変条件にしておけば、新しいコマンドを足したときの無視の書き忘れを `Fuzz` が見つける。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
