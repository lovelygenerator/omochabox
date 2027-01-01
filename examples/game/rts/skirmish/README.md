# 小競り合い(skirmish)

2人がそれぞれ拠点でユニットを作り、移動・進撃を指示して、相手の拠点を壊したほうが勝つ小さな RTS です。
相手のユニットは、味方の視界の中だけ見えます(霧)。仕様は [SPEC.md](SPEC.md)。

チュートリアル(`examples/tutorial/`)を読み終えた人が、もう一回り大きなゲームの書き方を見るための見本です。

## 見どころ

| 見どころ | どこを読むか |
|---|---|
| 多数の個体の相互作用を純粋関数で書く(索敵・追跡・攻撃先の選択) | `src/skirmish.rs` の `advance` / `fight` と `Grid` |
| 同時解決: ルールの初めの配置で全員の判断を決めてから、まとめて当てる | 同上。点対称に映した対戦で結果も入れ替わること(`tests/invariants.rs`) |
| コマンドは意図、結果はステップ(指示は命令を書き換えるだけ) | `rules::move_to` / `attack` / `stop` と、不変条件の「コマンドは位置と体力を変えない」 |
| 似たものはデータで(3種のユニットを型に分けず、表と相性の関数で書く) | `src/skirmish/kind.rs` |
| 位置で決まる見え方(霧)。見えている陣営をルールが計算してイベントに持たせる | `Sight`・`seen_at`・`Visibility` の実装、`src/skirmish/view.rs` |
| 近傍の探索は1ステップごとの一時の格子(状態に持たない)。結果が総当たりと同じことをテストで確かめる | `Grid` と単体テスト |
| 遊び手(4つの作戦)の総当たりで、結果の分布を数える | `src/bot.rs`・`tests/measure.rs` |
| 差分・直列化・ロックステップ通信 | `src/skirmish/wire.rs`・`tests/delta_wire.rs`・`tests/lockstep.rs` |
| ルールを変えずに画面を付ける(マウスで選んで指示する。霧の外は暗く) | `view/src/main.rs` |

## 読む順

1. [SPEC.md](SPEC.md) の 1 章(5つの問い)と 5 章(ルール)
2. `src/skirmish/kind.rs`(種類の表)→ `src/skirmish.rs`(状態・コマンド・ステップのルール・見え方)
3. `src/check.rs`(不変条件)→ `tests/invariants.rs`(`Fuzz`・公平さ・霧)
4. `scenarios/` の台本と期待ログ(`fog.scn` と `fog_red.scn` を並べて読むと霧が分かる)
5. `src/bot.rs` と `tests/measure.rs`(遊び手と計測)
6. `view/src/main.rs`(画面)

## 試す

```sh
cargo run -p game-rts-skirmish -- skirmish examples/game/rts/skirmish/scenarios/orders.scn      # 台本を流す(審判から)
cargo run -p game-rts-skirmish -- skirmish examples/game/rts/skirmish/scenarios/fog.scn --as red # 赤から見る
cargo run -p game-rts-skirmish -- skirmish --commands                                           # コマンドの一覧
cargo test -p game-rts-skirmish                                                                 # 不変条件・網羅・台本
cargo test --release -p game-rts-skirmish --test measure -- --ignored --nocapture               # 作戦の総当たり
cargo run -p game-rts-skirmish-view                                                             # 画面で遊ぶ(赤が自分、青は遊び手)
```

画面の操作: 左ドラッグで赤のユニットを選ぶ(Shift で足す)・右クリックで移動・A を押しながら右クリックで進撃・S で停止・1/2/3 で歩兵・弓兵・騎兵を作る・V で見る人(赤 → 青 → 観戦者 → 審判)を切り替える・Space で一時停止・R で最初から。

## 写すとき

- ルールは `src/` の `main.rs`・`narration.rs` 以外に置き、`omochabox` だけを使う(`clippy.toml` で `HashMap`・時刻を禁止)
- 位置で決まる見え方は、イベントに「見えている陣営」を持たせると `Visibility::event_scope` だけで書ける。計算はルールの初めの配置で行い、不変条件で作り直した値と比べる
- 遊び手は自分の見え方(`view`)だけを読む。ルールと同じ受理の検査(`can_train` / `can_order`)を呼び、検査を写さない
