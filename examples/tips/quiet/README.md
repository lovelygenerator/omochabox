# quiet: 長いログから細かい出来事を省く

**やりたいこと**: 毎ステップ起きる細かい出来事のせいで、長い台本の期待ログが読めない。

**使う機能**: `Narrate::minor`・台本の `#!quiet`(と `#!format brief`)

## 読む順

1. src/narration.rs(`minor` で細かい出来事を決める)
2. scenarios/day.scn(`#!quiet`)と short.scn(省かない)
3. tests/quiet.rs(網羅は省かずに数える)

## 試す

```sh
cargo run -p tip-quiet -- cuckoo examples/tips/quiet/scenarios/day.scn
```

## ポイント

- どれが細かいかは表示の側(`Narrate::minor`)で決める。ルールは変えない。
- 期待ログを文字列で間引かない。省くものはイベントで決める。
- 何も起きなかった操作の行も省きたいときは `#!format brief`(遊び手の操作列を書き出した台本など)。
- `Fuzz`・`Coverage` は省かずに数える。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
