# grid-delta: 大規模(格子と差分)

**やりたいこと**: 点や単位が数千になっても近傍探索を速く保ちたい。変わった部分だけを通信・描画側へ渡したい。

**使う機能**: 一時の一様格子(状態に持たない)/ `omochabox::Diff` / `delta::Tracked`・`Replica`

## 読む順

1. src/lib.rs(`Grid`・`gather`・`Diff` の実装)
2. tests/grid.rs(格子と全員探索の一致、差分の写し)

## 試す

```sh
cargo test -p tip-grid-delta
cargo test --release -p tip-grid-delta -- --ignored --nocapture   # 速さの目安
```

## ポイント

- 格子は1ティックごとに作り直す一時データ。状態に持つと更新と不変条件が増える。結果が全員を調べる探索と同一であることをテストで確かめる。
- 反復順が決まるよう `BTreeMap` を使う(`HashMap` は使わない)。
- 差分の求め方(どの粒度で比べるか)は状態ごとに決める。`apply(old, diff(old, new)) == new` が約束。
- 差分追跡の費用は素の実行の約10〜20%増(skirmish での計測)。必要になるまで入れなくてよい。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
