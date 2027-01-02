# reversi

8×8 の盤で相手の石を挟んで返す、リバーシです。黒(先手)と白(後手)の2人で、乱数も隠れた情報もありません。
仕様は [SPEC.md](SPEC.md)。[playground](https://lovelygenerator.github.io/omochabox/) でも遊べます。

ゲームの見本の中で、ルールが最も短いものです。チュートリアルの次に、対戦ゲームの盤・手番・遊び手の書き方を見るときに読んでください。

## 見どころ

| 見どころ | どこを読むか |
|---|---|
| 盤を部品の格子(`omochabox_kit::Grid`)で持ち、升を自分の型 `Square` で引く | `src/reversi/board.rs` |
| 合法手をゲーム側の公開関数にし、ルール・遊び手・画面・表示が同じものを使う | `Board::flips`・`Reversi::legal_moves` |
| 置いた後の続き(自動のパス・終局)を1つの関数にまとめ、`Outcome::then` でつなぐ | `settle`、`scenarios/pass.scn`・`wipeout.scn` |
| 手順の数を公表されている値と比べて、合法手の漏れと余りを見つける | `tests/` の手順の数の検査 |
| 強さと性格の違う対戦相手を、表に1行ずつ足す(先読みは `omochabox-bot` の部品) | `src/bot.rs`、`tests/measure.rs` |
| 返る動きを、ルールを変えずに出来事 `Event::Flipped` から作る | `view/src/main.rs` |

## 読む順

1. [SPEC.md](SPEC.md) の 1〜4 章
2. `src/reversi.rs`(状態・コマンド・ルール)と `src/reversi/board.rs`(返す石と合法手)
3. `scenarios/` の台本と期待ログ(`opening.scn` → `pass.scn` → `match.scn`)
4. `src/bot.rs` と `view/src/main.rs`

## 試す

```sh
cargo run -p game-boardgame-reversi -- reversi examples/game/boardgame/reversi/scenarios/opening.scn       # 台本のログ
cargo run -p game-boardgame-reversi -- reversi --commands                                                 # コマンドの一覧
cargo test -p game-boardgame-reversi                                                                      # 不変条件・手順の数・台本
cargo run -p game-boardgame-reversi-view                                                                  # 画面で遊ぶ(黒が自分)
cargo run -p game-boardgame-reversi-view -- examples/game/boardgame/reversi/scenarios/match.scn           # 台本を画面で再生
```

画面の操作: 点のある升をクリックで置く。S で人の席(黒・白・2人とも・眺める)、B で対戦相手(強さと性格)、G で投了、R で最初から。

![遊び手どうしで進めた reversi の画面](../../../../docs/img/reversi-play.png)
