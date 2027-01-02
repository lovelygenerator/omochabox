# omochabox-bot

[English](https://github.com/lovelygenerator/omochabox/blob/main/omochabox-bot/README.md) | 日本語

[`omochabox`](https://crates.io/crates/omochabox) で書いたゲームの対戦相手(コンピュータ)を作るクレートです。考え方は共通の部品、強さと性格はデータです。依存はコアだけです。

- `Bot`: どの対戦相手にも共通の形。自分の役割から見えるものを受け取り、コマンドを返す。画面(`ask`)とテスト(`omochabox_runtime::testing::Seats::bot`)が同じ相手を呼ぶ
- `search`: 2人が交互に指す、隠れた情報のないゲームの先読み。ゲーム側が書くのは、合法手・手を当てた局面・局面の点数
- `Skill`: 強さ。何手先まで読むか・どのくらい間違えるか・どのくらい手を選ぶか
- `Npc`: 対戦相手。名前・強さ・性格の組

```rust
pub const ROSTER: &[Npc<Style>] = &[
    Npc::new("novice", Skill::new(1).slip(50).margin(20), BALANCED),
    Npc::new("expert", Skill::new(3), BALANCED),
    Npc::new("greedy", Skill::new(3), GREEDY), // 読む深さは同じで、好みだけが違う
];
```

説明は[対戦相手のリファレンス](https://github.com/lovelygenerator/omochabox/blob/main/docs/reference/bot.md)を見てください。

## ライセンス

MIT OR Apache-2.0 のどちらかを選んで利用できます。

## リポジトリ

https://github.com/lovelygenerator/omochabox
