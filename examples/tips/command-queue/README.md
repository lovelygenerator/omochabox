# command-queue: 複数人の入力順

**やりたいこと**: 複数のプレイヤーのコマンドを、届いた順に関係なく同じ順で適用したい。

**使う機能**: `sync::CommandQueue` / `PlayerCommand` / `PlayerId` / `RejectReason` / `state_hash`・`first_desync`

## 読む順

1. src/lib.rs
2. tests/queue.rs

## 試す

```sh
cargo test -p tip-command-queue
```

## ポイント

- 同ティックのコマンドは (プレイヤー番号, プレイヤー内の送信順) の昇順で、そのティックの `step` の前に適用される。
- 遅れて届いたコマンドと重複は拒否する。勝手に巻き戻さない(巻き戻しは写し + `replay`)。
- 状態ハッシュは `Debug` 表記の FNV-1a 64bit。ティックごとのハッシュ列を比べて、最初にずれたティックを見つける。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
