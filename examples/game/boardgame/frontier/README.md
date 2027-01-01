# frontier

2〜4人が六角形の砂漠に野営地・宿場町・街道を建て、サイコロで資源を集め、交易し、先に目標点(10 点)に達した人が勝つボードゲームです。
仕様は [SPEC.md](SPEC.md)。

チュートリアル(`examples/tutorial/`)を読み終えた人が、ルールの多い多人数のゲームの書き方を見るための見本です。

## 見どころ

| 見どころ | どこを読むか |
|---|---|
| 複数人を同時に待つ(7 の捨て札・申し出への答え)。入れる順は結果に効かない | `rules::discard` / `accept` / `reject`、`status`(`Status::awaiting_from`)、`tests/discard_order.rs` |
| 一部の人にだけ見える出来事(奪った札・買った計画カード)と、決着まで伏せた得点 | `Visibility` の実装(`Scope::Redacted`)、`src/frontier/view.rs`、`scenarios/*_secret.scn` |
| 決着の形: 結果のラベル・各席の得点・順位(同点は同じ組) | `status` と `standings`、`scenarios/timeout.scn` |
| 盤の幾何と識別子(タイル `h5`・頂点 `v12`・辺 `e30`)、隊商路(最長の道筋) | `src/frontier/board.rs`、`check::trail_length`、`tests/trails.rs` |
| 受理の検査をゲーム側の公開関数にし、ルール・遊び手・画面が同じ関数を使う | `src/frontier/check.rs`・`choices` |
| 建設を優先する遊び手 | `src/bot.rs`、`tests/measure.rs` |
| ルールを変えずに画面を付ける(盤をクリックして建てる。ほかの席は遊び手) | `view/src/main.rs` |

## 読む順

1. [SPEC.md](SPEC.md) の 1 章(5つの問い・流れ)と 4 章(コマンド)
2. `src/frontier.rs`(状態・コマンド・ルール・見え方)と `src/frontier/check.rs`(受理の検査と計算式)
3. `scenarios/` の台本と期待ログ(`setup.scn` → `storm.scn` → `trade.scn` → `secret.scn` と `p3_secret.scn`)
4. `tests/invariants.rs`(不変条件と `Fuzz`)
5. `src/bot.rs` と `view/src/main.rs`

## 試す

```sh
cargo run -p game-boardgame-frontier -- frontier examples/game/boardgame/frontier/scenarios/storm.scn          # 審判から
cargo run -p game-boardgame-frontier -- frontier examples/game/boardgame/frontier/scenarios/secret.scn --as p3 # p3 から
cargo run -p game-boardgame-frontier -- frontier --commands                                                   # コマンドの一覧
cargo test -p game-boardgame-frontier                                                                         # 不変条件・網羅・台本
cargo test --release -p game-boardgame-frontier --test measure -- --ignored --nocapture                       # 遊び手の計測
cargo run -p game-boardgame-frontier-view                                     # 画面で遊ぶ(p1 が自分、ほかは遊び手。3人)
cargo run -p game-boardgame-frontier-view -- --players 4 --seed 7             # 人数と盤のシード
cargo run -p game-boardgame-frontier-view -- --watch                          # 全員を遊び手に任せて眺める
```

画面の操作: 頂点をクリックで野営地(自分の野営地なら宿場町)・辺をクリックで街道・タイルをクリックで砂嵐を動かす。
サイコロ・計画カード・手番の終わり・申し出への答えは右の欄のボタン。交易と捨て札は、資源の「give +」「get +」で組を作ってからボタンを押す。
V で見る人(p1 → … → 観戦者 → 審判)を切り替える。

![4人を遊び手に任せた frontier の画面](../../../../docs/img/frontier-watch.png)

## 写すとき

- 受理の検査(置けるか・払えるか)はゲーム側の公開関数(`check::*`)にし、ルールと遊び手が同じ関数を呼ぶ。遊び手の側に検査を写さない
- 複数人を待つゲームは、待っている席を `Status::awaiting_from` に渡す。入れる順で結果が変わらないことをテストで確かめる
- 伏せる値はイベントの型(`Option`)で表し、ルールは `Some` で出す。伏せた形は `Visibility::event_scope` が作る
