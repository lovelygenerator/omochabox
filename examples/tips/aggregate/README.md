# aggregate: 複数個体・同時解決

**やりたいこと**: 複数の個体が互いに作用する(索敵・攻撃など)ルールを、純粋関数のまま書きたい。

**使う機能**: 個体のルール(`Unit::take_damage`)/ 集約のメソッド(ドメインサービス `Battle::target_of`)/ 同時解決の `on_step` / `Fuzz`

## 読む順

1. src/lib.rs(個体 → 集約 → ルールの順)
2. tests/battle.rs(相打ち・判断は開始時点の状態で決まる・不変条件)

## 試す

```sh
cargo test -p tip-aggregate
```

## ポイント

- 個体のルールは個体だけを見る。複数個体にまたがる判断は集約のメソッドに置く。
- 同時解決: 全員の判断をステップ開始時点の状態で決めてから、まとめて適用する。処理順に依らず、相打ちも自然に起きる。
- 集約は id の昇順で持つなど、順序を決めておく(決定論のため)。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
