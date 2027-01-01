# delve

全10階のダンジョンを1人で降りるローグライクです。10階の下り階段を降りるとクリア、HP が 0 になると終わり。
プレイヤーが行動したときだけ時間が進み、マップは階ごとにシードから作ります。仕様は [SPEC.md](SPEC.md)。

チュートリアル(`examples/tutorial/`)を読み終えた人が、1人用で状態の大きいゲームの書き方を見るための見本です。

## 見どころ

| 見どころ | どこを読むか |
|---|---|
| ステップを使わない行動駆動の時間(1コマンドの中で、行動 → 敵の段 → ターンの終わり) | `src/delve.rs` の R-040・R-041 |
| 乱数を用途で分ける(階の生成は (シード, 階) だけで決まる) | `src/delve/gen.rs`、`tests/generation.rs` |
| 履歴で決まる見え方(記憶したマス・見えている敵・識別したアイテムの名前) | `src/delve/view.rs`、`scenarios/play_view.scn` |
| 20 種のアイテムを種類の表と効果の関数で | `src/delve/data.rs`、`scenarios/items.scn` |
| 途中の写しから続けても同じ結果 | `tests/invariants.rs` の `スナップショットから続けても同じ結果になる` |
| 慎重に探索する遊び手 | `src/bot.rs`、`tests/measure.rs` |
| ルールを変えずに画面を付ける(プレイヤー視点のタイル画面) | `view/src/main.rs` |

## 読む順

1. [SPEC.md](SPEC.md) の 1 章(5つの問い)と 5.4 章(時間の進み方)
2. `src/delve.rs`(状態・コマンド・時間の進み方)→ `src/delve/data.rs`(敵・アイテムの表)→ `src/delve/gen.rs`(階の生成)
3. `src/delve/view.rs`(見え方)と `scenarios/play_view.scn`(プレイヤーから見たログ)
4. `tests/invariants.rs`(不変条件と `Fuzz`)
5. `src/bot.rs` と `view/src/main.rs`

## 試す

```sh
cargo run -p game-roguelike-delve -- delve examples/game/roguelike/delve/scenarios/combat.scn          # 審判から
cargo run -p game-roguelike-delve -- delve examples/game/roguelike/delve/scenarios/play_view.scn      # プレイヤーから(#!as player)
cargo run -p game-roguelike-delve -- delve --commands                                                # コマンドの一覧
cargo test -p game-roguelike-delve                                                                   # 不変条件・網羅・台本
cargo test --release -p game-roguelike-delve --test measure -- --ignored --nocapture                 # 遊び手の計測
cargo run -p game-roguelike-delve-view                     # 画面で遊ぶ
cargo run -p game-roguelike-delve-view -- --seed 42 --auto # シードを選び、遊び手に任せて眺める
```

画面の操作: 移動はテンキー・hjklyubn・矢印キー、`.` で待つ、Enter で降りる。G で使う・Z で振る・T で投げる・D で置く・E で装備(持ち物の文字 a〜t、振る・投げるは続けて方向)。Esc でやめる。Tab で遊び手に任せる / 戻す、V で見る人(プレイヤー ⇔ 審判)、R で新しいシード。

![遊び手に任せた delve の画面(プレイヤー視点)](../../../../docs/img/delve-auto.png)

## 写すとき

- 行動駆動のゲームは、1コマンドの中で「次に入力できるまで」時間を進める。`ON_STEP` は空のままでよい
- 見え方の関数(`view`)に、見せてよい値だけを入れる。伏せる値は型(`Option`)で表すと、遊び手・画面・ログが漏らさない
- 生成用の乱数を進行用と分けると、途中の操作を変えても次の階が変わらず、台本の期待ログが崩れにくい
