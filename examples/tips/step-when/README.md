# step-when: 局面によって時間を止める

**やりたいこと**: 始める前・一時停止・選択中・決着の後など、局面によってステップのルールを止めたい。

**使う機能**: `#[rule(step_when)]`・`#[rule(on_step, order = N, always)]`・`Fuzz::check_op`・`testing::Op`

## 読む順

1. src/lib.rs(`step_when` と `always` の `wall`)
2. tests/step_when.rs(止めている間は壁の時計だけが進むことを `check_op` で確かめる)

## 試す

```sh
cargo test -p tip-step-when
```

## ポイント

- 各ルールに同じ `if paused` を書かない。条件は `step_when` に1つだけ書く。
- 条件はルールごとに、その時点の状態で調べる(前のルールで止まったら、後のルールは動かない)。
- `check_op` には直前の操作(`Op::Rule(名前)` / `Op::Step` / `Op::Command`)が渡るので、「止まっている間のステップは何も変えない」を不変条件にできる。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
