# chess

FIDE の規則によるチェスです。白(先手)と黒(後手)の2人で、乱数も隠れた情報もありません。
仕様は [SPEC.md](SPEC.md)。[playground](https://lovelygenerator.github.io/omochabox/) でも遊べます。

例外の多い決まり(キャスリング・アンパッサン・昇格・引き分け)を、純粋関数でどう分けて書くかを見るための見本です。先に [reversi](../reversi) を読むと、同じ形の小さい版が分かります。

## 見どころ

| 見どころ | どこを読むか |
|---|---|
| 1手の可否と盤の変化を「局面」の純粋関数にし、対局のルール(提案・請求・決着)と分ける | `src/chess/position.rs` と `src/chess.rs` |
| 受け付けなかった理由を1つずつ返す(権利がない・間に駒がある・利きがある など) | `Position::judge`、`scenarios/refuse.scn` |
| 手の後の判定(詰み・自動の引き分け)を1つの関数にまとめ、`Outcome::then` でつなぐ | `settle` |
| 世の中の表記(FEN・SAN)を、コマンドの引数と出来事に使う | `src/chess/notation.rs`、`scenarios/castling.scn` |
| 手順の数を、6つの局面の公表値と比べて、合法手の漏れと余りを見つける | `tests/` の手順の数の検査 |
| 強さと性格の違う対戦相手を表に並べ、駒の取り合いは終わるまで読む | `src/bot.rs`、`tests/measure.rs` |
| ルールを変えずに画面を付ける(動ける升はルールの関数に聞く) | `view/src/main.rs`(駒の絵は `men.rs`) |

## 読む順

1. [SPEC.md](SPEC.md) の 1〜4 章
2. `src/chess.rs`(状態・コマンド・ルール)
3. `src/chess/piece.rs` → `position.rs`(合法手)→ `notation.rs`
4. `scenarios/` の台本と期待ログ(`opera.scn` → `castling.scn` → `threefold.scn`)
5. `src/bot.rs` と `view/src/main.rs`

## 試す

```sh
cargo run -p game-boardgame-chess -- chess examples/game/boardgame/chess/scenarios/opera.scn         # 実際の棋譜を詰みまで
cargo run -p game-boardgame-chess -- chess --commands                                               # コマンドの一覧
cargo test -p game-boardgame-chess                                                                  # 不変条件・手順の数・台本
cargo run -p game-boardgame-chess-view                                                              # 画面で遊ぶ(白が自分)
cargo run -p game-boardgame-chess-view -- examples/game/boardgame/chess/scenarios/opera.scn         # 台本を画面で再生
```

画面の操作: 駒をクリックし、印の付いた升をクリックで動かす(昇格は4つの駒から選ぶ)。S で人の席(白・黒・2人とも・眺める)、
B で対戦相手(強さと性格)、D で引き分け(請求できるときと、2人で遊ぶとき)、G で投了、R で最初から。

![実際の棋譜を再生した chess の画面](../../../../docs/img/chess-opera.png)
