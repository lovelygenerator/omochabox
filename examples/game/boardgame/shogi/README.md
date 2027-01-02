# shogi

本将棋です。先手と後手の2人で、乱数も隠れた情報もありません。ルールは日本将棋連盟の対局規則によります。
仕様は [SPEC.md](SPEC.md)。[playground](https://lovelygenerator.github.io/omochabox/) でも遊べます。

取った駒を打てるゲームで、打つ手の禁じ手と千日手を純粋関数でどう書くかを見るための見本です。先に [chess](../chess) を読むと、同じ形で持ち駒のない版が分かります。

## 見どころ

| 見どころ | どこを読むか |
|---|---|
| 動かす手と打つ手を、1つの型(`Move`)と1つのコマンドで扱う | `src/shogi/piece.rs`、`scenarios/drop.scn` |
| 取った駒の成りを戻して持ち駒に加える。盤と持ち駒を合わせた枚数は変わらない | `Position::apply`、`tests/common/mod.rs` の不変条件 |
| 打ち歩詰めを「打った後に相手の合法手がないか」で調べる。判定の中で同じ判定が繰り返されない理由も書く | `Position::mates_with_pawn`、`scenarios/pawn_drop_mate.scn` |
| 千日手と連続王手を、局面の履歴だけから決める | `Shogi::perpetual_checker`、`scenarios/perpetual.scn` |
| 後手の動きを、先手の動きの表から向きを変えて求める | `Square::offset` |
| 棋譜の表記(右・左・直・上・寄・引・打)を局面から作り、400 年前の棋譜で確かめる | `src/shogi/notation.rs`、`scenarios/oldest.scn` |
| ルールを変えずに画面を付ける(動ける升・打てる升はルールの関数に聞く) | `view/src/main.rs`(駒の絵は `men.rs`) |

## 読む順

1. [SPEC.md](SPEC.md) の 1〜4 章
2. `src/shogi.rs`(状態・コマンド・ルール)
3. `src/shogi/piece.rs` → `position.rs`(合法手)→ `notation.rs`
4. `scenarios/` の台本と期待ログ(`oldest.scn` → `drop.scn` → `perpetual.scn` → `declare.scn`)
5. `src/bot.rs` と `view/src/main.rs`

## 試す

```sh
cargo run -p game-boardgame-shogi -- shogi examples/game/boardgame/shogi/scenarios/oldest.scn         # 実際の棋譜を投了まで
cargo run -p game-boardgame-shogi -- shogi --commands                                                # コマンドの一覧
cargo test -p game-boardgame-shogi                                                                   # 不変条件・手順の数・台本
cargo run -p game-boardgame-shogi-view                                                               # 画面で遊ぶ(先手が自分)
cargo run -p game-boardgame-shogi-view -- examples/game/boardgame/shogi/scenarios/oldest.scn          # 台本を画面で再生
```

画面の操作: 駒か持ち駒をクリックし、印の付いた升をクリックで指す(成るかを選べるときは2つの駒から選ぶ)。S で人の席(先手・後手・2人とも・眺める)、
B で対戦相手(強さと性格)、D で入玉宣言(できるときだけ)、G で投了、R で最初から。

![実際の棋譜を再生した shogi の画面](../../../../docs/img/shogi-oldest.png)

画面の漢字は [Shippori Mincho](https://github.com/fontdasu/ShipporiMincho)(SIL Open Font License 1.1。`view/assets/OFL.txt`)から、使う字だけを抜き出したものです。
