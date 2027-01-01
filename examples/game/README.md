# game: 見本のゲーム

`examples/game/<ジャンル>/<ゲーム>/` の2段。1ゲーム = 1クレート `game-<ジャンル>-<ゲーム>`。ルール(`src/*.rs`)・遊び手(`src/bot.rs`)・表示(`narration.rs`)・CLI(`main.rs`)・台本(`scenarios/`)・テスト(`tests/`)・画面(`view/`)がそろっています。

どれも設計書 `SPEC.md` を先に書き、それだけを見て実装しました。雛形は [docs/templates/GAME_SPEC.md](../../docs/templates/GAME_SPEC.md)。

| ゲーム | クレート | 内容 |
|---|---|---|
| [rts/skirmish](rts/skirmish) | `game-rts-skirmish` | 2人の小さな RTS。ティック制・拠点と生産・3種の相性・霧(位置で決まる見え方)・同時解決・差分とロックステップ |
| [boardgame/frontier](boardgame/frontier) | `game-boardgame-frontier` | 2〜4人の隊商のボードゲーム。六角形の砂漠の頂点と辺・サイコロの生産・複数人を同時に待つ捨て札・一部の人にだけ見える出来事・交易の申し出と応答・計画カード・隠れた得点での勝利と順位 |
| [roguelike/delve](roguelike/delve) | `game-roguelike-delve` | 全10階を1人で降りるローグライク。行動駆動の時間・階ごとの生成・視界と記憶で決まる見え方・未識別のアイテム・仕込みのコマンド |

動かし方(台本のログ): `cargo run -p game-rts-skirmish -- skirmish examples/game/rts/skirmish/scenarios/battle.scn`

遊ぶ(画面): `cargo run -p game-rts-skirmish-view` / `cargo run -p game-boardgame-frontier-view` / `cargo run -p game-roguelike-delve-view`
