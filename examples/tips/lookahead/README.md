# lookahead: 先読みする遊び手に乱数の未来を見せない

**やりたいこと**: 先を試して選ぶ遊び手を書きたいが、乱数で決まる未来(次の目・次の札)は見せたくない。

**使う機能**: `testing::Lookahead::new` / `reseeded`・`omochabox::Reseed`

## 読む順

1. src/lib.rs(コイン当て。`Reseed` の実装は末尾の数行)
2. tests/lookahead.rs(乱数ごと複製すると全部当たり、差し替えると半分ほど)

## 試す

```sh
cargo test -p tip-lookahead -- --nocapture
```

## ポイント

- `Lookahead::new` は状態を乱数ごと複製するので、乱数の未来まで見える。`Lookahead::reseeded` は写しの乱数を別のシードに入れ替える。
- 1手の候補どうしは同じシードで比べる。シードは遊び手に渡された `Rng` から引く。
- ルールの実行(台本・`Fuzz`・ランタイム)は `Reseed` を使わないので、実装しても期待ログは変わらない。
- 「次に何が出るか」を状態に並べると、乱数を差し替えても見えたまま。引くときに乱数で決める形にする。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
