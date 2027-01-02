# omochabox リファレンス

書式・規約・API の約束を引くための文書である。考え方と組み立て方は [ガイド](../guide/README.md)、API の細部は rustdoc に書く。

| ファイル | 中身 |
|---|---|
| [rules.md](rules.md) | `#[rules]` の書き方と生成されるもの、`derive(Arg)` の指定、集約の持ち方、乱数 |
| [scenario.md](scenario.md) | 台本の書式(行の種類・先頭の指定・展開・エラー) |
| [log.md](log.md) | text・brief・jsonl の形式と互換性の約束、表示(`Narrate`)、役割と見え方(`Visibility`) |
| [cli.md](cli.md) | CLI の引数と、台本の先頭の指定との優先順位 |
| [testing.md](testing.md) | テスト補助(`Fuzz`・`Coverage`・`Driver`・`Tally`・`Lookahead` など)と状態遷移図 |
| [runtime.md](runtime.md) | `Runtime` とその実装、通信の約束、画面の作り方 |
| [kit.md](kit.md) | 部品のクレート `omochabox-kit`(格子・乱数の流れ・予定表) |
| [bot.md](bot.md) | 対戦相手のクレート `omochabox-bot`(共通の形・先読み・強さと性格) |
| [catalog.md](catalog.md) | メカニクスのカタログ `omochabox-cli`(検索・足場の生成・用語集と文書への用語リンク) |

全体の目的・用語・構成は [仕様の概要](../spec.md)。
