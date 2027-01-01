# replay-snapshot: 記録・再生・途中再開

**やりたいこと**: コマンド列を記録して同じ結果を再現したい。長い試合を途中から再開したい。遅れて届いた入力を、巻き戻して取り込みたい。

**使う機能**: `Recorded` / `replay` / `ValueRuntime::snapshot`・`from_snapshot` / `omochabox::Wire` / `format_command` / `sync::Rollback`

## 読む順

1. src/lib.rs(`Tally` と `Wire` の実装)
2. tests/replay.rs
3. tests/rollback.rs(巻き戻し)

## 試す

```sh
cargo test -p tip-replay-snapshot
```

## ポイント

- 保存するのはコマンド列。イベントは使い捨てで、必要なら再生すれば出てくる。
- 写しから再開するときは、同じ記録をそのまま `replay` に渡す(写しより前のコマンドは飛ばされる)。
- 待たずに進めて、遅れて届いたコマンドを後から取り込むなら `sync::Rollback`。過去のティックのコマンドを `submit` すると、次の `advance` でそのティックの写しからやり直す。
- 状態を1行の文字列にするには `Wire` を実装する。浮動小数には実装されない(ネットワークで交換する値には整数か固定小数点を使う)。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
