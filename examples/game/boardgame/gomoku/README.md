# gomoku

15×15 の盤に交互に石を置き、先に5つ並べた側が勝つ、五目並べです。黒(先手)と白(後手)の2人で、乱数も隠れた情報もありません。
黒の禁じ手(三三・四四・長連)は、始める前に有無を選べます。既定はなしです。
仕様は [SPEC.md](SPEC.md)。[playground](https://lovelygenerator.github.io/omochabox/) でも遊べます。

## 見どころ

| 見どころ | どこを読むか |
|---|---|
| 設定で変わるルール(勝ちの条件と置けない所)を、盤の純粋関数に設定を渡すだけで書く | `Rule`・`Board::winning`・`Board::is_legal` |
| 三三の「達四にする1手が禁じ手なら数えない」を、同じ関数の入れ子で書く | `Board::foul`・`Board::is_three` |
| 速い判定を、規則の文をそのまま総当たりにした遅い判定と比べて確かめる | `tests/fouls.rs` |
| 読む手を絞り、応手が決まっている局面だけ先まで読む。強さと性格の違う対戦相手を表に並べる | `src/bot.rs`、`tests/measure.rs` |
| 勝った並びの印を、ルールを変えずに出来事 `Event::Lined` から描く | `view/src/main.rs` |

## 読む順

1. [SPEC.md](SPEC.md) の 1〜5 章
2. `src/gomoku.rs`(状態・コマンド・ルール)と `src/gomoku/board.rs`(並びと禁じ手)
3. `scenarios/` の台本と期待ログ(`opening.scn` → `fouls.scn` → `match.scn`)
4. `src/bot.rs` と `view/src/main.rs`

盤・手番・遊び手の基本の形は、もっと短い [reversi](../reversi) で先に見てください。

## 試す

```sh
cargo run -p game-boardgame-gomoku -- gomoku examples/game/boardgame/gomoku/scenarios/opening.scn       # 台本のログ
cargo run -p game-boardgame-gomoku -- gomoku --commands                                                # コマンドの一覧
cargo test -p game-boardgame-gomoku                                                                    # 不変条件・禁じ手・台本
cargo run -p game-boardgame-gomoku-view                                                                # 画面で遊ぶ(黒が自分)
cargo run -p game-boardgame-gomoku-view -- examples/game/boardgame/gomoku/scenarios/match.scn          # 台本を画面で再生
```

画面の操作: 交点をクリックで置く(赤い × は黒の禁じ手)。F で禁じ手の有無(最初からになる)、S で人の席(黒・白・2人とも・眺める)、B で対戦相手(強さと性格)、G で投了、R で最初から。

![遊び手どうしの1局で、白が5つ並べた gomoku の画面](../../../../docs/img/gomoku-play.png)
