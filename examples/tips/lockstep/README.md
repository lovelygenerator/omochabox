# lockstep: 通信で同期

**やりたいこと**: 複数人でコマンドだけを送り合って、全員を同じ状態に進めたい。途中参加もさせたい。

**使う機能**: `net::Lockstep` / `Transport` / `Loopback` / `Message` / `Wire` / `Snapshot`

## 読む順

1. src/lib.rs(`Rope` と `Wire` の実装)
2. tests/lockstep.rs

## 試す

```sh
cargo test -p tip-lockstep
```

## ポイント

- 流れ: `command` で出す → `end_turn` → `poll` で取り込む → `try_advance`。全員の分が揃うまで進まない。
- `Transport`(1行を送る・受ける)だけを定義している。ソケットなどは自分で実装する。テストでは `Loopback` を使う。
- 進めたあとにハッシュを交換するので、`desync()` でずれたティックが分かる。途中参加は写し(`Message::snapshot`)から。
- 含めないもの: 欠落の再送・認証・遅延補償(入力遅延・巻き戻し)。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
