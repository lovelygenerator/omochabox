# examples

`omochabox` の見本。4つに分けています。どれも `publish = false` のクレートで、`cargo run -p <クレート名>` で動かせます。
公開している見本のゲーム11本は、[playground](https://lovelygenerator.github.io/omochabox/) でブラウザからも遊べます。

| 区分 | 何があるか | 読む順 |
|---|---|---|
| [tips/](tips/README.md) | やりたいこと別の記載例。最小構成と、機能ごとの小さな見本 | まずここ。`minimal` から |
| [game/](game/README.md) | 題材ごとのルール一式(ルール・表示・CLI・台本・テスト) | tips で足りないとき、実物の規模で見たいとき |
| [tutorial/](../docs/guide/02-tutorial.md) | ガイドのチュートリアル5回(ルール・台本・テスト・画面 `view/`) | ガイドと一緒に、1回目から |
| [misc/](misc/README.md) | 見本のルールの純粋さの検査(`purity`) | 規約を確かめたいとき |

## 共通の約束

- 1項目 = 1クレート。コピーして自分のゲームのひな形にできる単位
- `src/` のルールのファイルは `omochabox` だけを使う(`main.rs` と `narration.rs` は runtime を使ってよい)。`misc/purity` が検査する
- 台本と期待ログは各クレートの `scenarios/` に置く
