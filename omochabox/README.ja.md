# omochabox(おもちゃ箱)

[English](https://github.com/lovelygenerator/omochabox/blob/main/omochabox/README.md) | 日本語

**面白さは、ルールにある。** ゲームのルール(メカニクス)だけを純粋関数で書き、
画面がなくても動かせて、テストできて、再現できるようにする Rust のフレームワークです。
このクレートはコアで、`Outcome`・`RuleSet`、ルール宣言マクロ `#[rules]` を持ちます。
描画・入力・音・アセットは含みません。

```rust
use omochabox::rules;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Counter(u32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Added(u32),
}

pub type Outcome = omochabox::Outcome<Counter, Event>;

#[rules]
pub mod rules {
    use super::*;

    /// 外から与える操作(コマンド)
    #[rule(command)]
    pub fn add(state: Counter, amount: u32) -> Outcome {
        Outcome::only_event(Counter(state.0 + amount), Event::Added(amount))
    }

    /// 毎ステップ order 順に適用されるルール
    #[rule(on_step, order = 1)]
    pub fn tick(state: Counter) -> Outcome {
        Outcome::unchanged(state)
    }
}
```

ルールの実行・台本・CLI・テスト補助は [`omochabox-runtime`](https://crates.io/crates/omochabox-runtime) にあります。
使い方の全体(5分で試す)は[リポジトリの README](https://github.com/lovelygenerator/omochabox/blob/main/README.ja.md)を見てください。

## ライセンス

MIT OR Apache-2.0 のどちらかを選んで利用できます。

## リポジトリ

https://github.com/lovelygenerator/omochabox
