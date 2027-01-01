# omochabox-godot

omochabox のルールを [Godot](https://godotengine.org) の中で動かすブリッジ(GDExtension)。crates.io には出していません(`publish = false`。リポジトリから使う)。

- ルールは Rust、画面・入力・音は Godot(シーンと GDScript)に置く
- 状態の正本は `Runtime` が値で持つ。Godot のノードは表示用の写しで、状態を直接書き換えない
- `Host` がコマンドの1行(台本と同じ書式)を溜め、`step`(ティック制)か `flush`(ターン制)でまとめて当てる
- `Present` を実装すると、イベントと状態を GDScript が読む `Dictionary` にできる
- 隠れ情報のあるゲームは `PresentAs` も実装し、見る人に見える状態だけを渡す。出来事は `Visibility::event_as` を通してからシグナルにする
- Godot 側も Rust で書くなら、`Host::push` にコマンドを、`step` の戻り値でイベントを、型のまま受け渡せる

godot-rust の `#[derive(GodotClass)]` は型引数を持てないので、Godot に見せるクラスはゲームごとに薄く1つ書く。

## 見本を動かす

| 見本 | 題材 | 見どころ |
|---|---|---|
| `examples/frog` | かえるの川わたり(チュートリアル第1回) | いちばん小さい形。1つのスクリプトで全部描く |
| `examples/skirmish` | 小競り合い(霧のある RTS) | ユニットごとのノードと id での対応・30Hz の動きの補間・霧と見る人の切り替え・マウスでの指示・相手役 |

どちらもルールのクレートは変えていない。Rust 1.94 以上と Godot 4.6 以上が要る(動作の確認は Linux の 4.7・4.8 だけ。Windows・macOS・Android・Web は未確認)。
下の `frog` を `skirmish` に変えれば、小競り合いも同じ手順で動く。操作は各 `main.gd` の先頭に書いてある。

```sh
cd omochabox-godot
cargo build -p godot-frog                                  # ライブラリを作る
godot --path examples/frog/project --import                # 最初の1回だけ
godot --path examples/frog/project                         # 遊ぶ(Enter = 始める、矢印キー / WASD = 跳ぶ)
```

Godot のエディタでは `examples/frog/project/project.godot` を開く。

引数は `--` の後に書く。`--play <台本>` で再生、`--shot <ティック> <png>` で画像に保存して終了。台本は絶対パスで渡す。`advance` と `step until …` のある台本は、ステップ数が状態で決まるので再生できない(読めない旨のエラーになる)。

## 検査

```sh
cargo test --workspace                                     # Godot なしで動く分
cargo build --workspace
GODOT=/path/to/godot cargo test --workspace -- --ignored   # 本物の Godot で台本を流し、Rust 版と比べる
```

Godot 4.7・4.8 は、拡張を初めて見つけた `--headless --import` の終了処理で異常終了することがある(プロジェクトの一覧は書き終わっていて、2回目からは起きない)。

## 書くときの約束

- 当たり判定・移動・乱数はルールだけで行う。Godot の物理やアニメーションの結果(浮動小数)をルールに戻さない
- ルールの1ティックは物理フレーム1回にそろえ(`physics_ticks_per_second`)、動きの補間は画面で行う
- 隠れ情報のあるゲームの画面は、`PresentAs::view_as` と `Visibility::event_as` を通したものだけを読む。前ティックの位置も、見えていたノードから取る
- 数の多い個体は `Dictionary` の配列ではなく `PackedInt32Array` などにまとめる(1,000 体 × 4 項目で約 1.2 ms と約 1 µs の差)

このブリッジのコードは MIT OR Apache-2.0、依存する godot-rust(gdext)は MPL-2.0。godot(gdext)は 0.x なので版を固定し、上げるときは専用の PR にする。godot 0.5.6 が Rust 1.94 を要求するため、本体の workspace(MSRV 1.75)には入れていない。
