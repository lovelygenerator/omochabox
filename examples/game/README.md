# game: 見本のゲーム

`examples/game/<ジャンル>/<ゲーム>/` の2段。1ゲーム = 1クレート `game-<ジャンル>-<ゲーム>`。ルール(`src/*.rs`)・遊び手(`src/bot.rs`)・表示(`narration.rs`)・CLI(`main.rs`)・台本(`scenarios/`)・テスト(`tests/`)・画面(`view/`)がそろっています。

どれも設計書 `SPEC.md` を先に書き、それだけを見て実装しました。雛形は [docs/templates/GAME_SPEC.md](../../docs/templates/GAME_SPEC.md)。

| ゲーム | クレート | 内容 |
|---|---|---|
| [rts/skirmish](rts/skirmish) | `game-rts-skirmish` | 2人の小さな RTS。ティック制・拠点と生産・3種の相性・霧(位置で決まる見え方)・同時解決・差分とロックステップ |
| [boardgame/frontier](boardgame/frontier) | `game-boardgame-frontier` | 2〜4人の隊商のボードゲーム。六角形の砂漠の頂点と辺・サイコロの生産・複数人を同時に待つ捨て札・一部の人にだけ見える出来事・交易の申し出と応答・計画カード・隠れた得点での勝利と順位 |
| [boardgame/reversi](boardgame/reversi) | `game-boardgame-reversi` | リバーシ。2人・完全情報・乱数なしのターン制。自動のパス・手順の数を公表値と比べる検査・3手先まで読む遊び手。ルールが最も短い見本 |
| [boardgame/chess](boardgame/chess) | `game-boardgame-chess` | チェス。特殊な手(キャスリング・アンパッサン・昇格)と引き分けの決まり・FEN と棋譜の表記・手順の数を公表値と比べる検査・取り合いまで読む遊び手 |
| [boardgame/shogi](boardgame/shogi) | `game-boardgame-shogi` | 本将棋。持ち駒と打つ手の禁じ手(二歩・打ち歩詰め)・千日手と連続王手・入玉宣言・SFEN と棋譜の表記・手順の数を公表値と比べる検査・取り合いまで読む遊び手 |
| [boardgame/gomoku](boardgame/gomoku) | `game-boardgame-gomoku` | 五目並べ。黒の禁じ手(三三・四四・長連)の有無を設定で切り替え・規則の文の総当たりと比べる検査・応手が決まった局面を先まで読む遊び手 |
| [roguelike/delve](roguelike/delve) | `game-roguelike-delve` | 全10階を1人で降りるローグライク。行動駆動の時間・階ごとの生成・視界と記憶で決まる見え方・未識別のアイテム・仕込みのコマンド |

動かし方(台本のログ): `cargo run -p game-rts-skirmish -- skirmish examples/game/rts/skirmish/scenarios/battle.scn`

遊ぶ(画面): `cargo run -p game-rts-skirmish-view` / `cargo run -p game-boardgame-frontier-view` / `cargo run -p game-boardgame-reversi-view` / `cargo run -p game-boardgame-chess-view` / `cargo run -p game-boardgame-shogi-view` / `cargo run -p game-boardgame-gomoku-view` / `cargo run -p game-roguelike-delve-view`
