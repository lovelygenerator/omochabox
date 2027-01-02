# omochabox-macros

[English](https://github.com/lovelygenerator/omochabox/blob/main/omochabox-macros/README.md) | 日本語

[`omochabox`](https://crates.io/crates/omochabox) のルール宣言マクロ `#[rules]` の実装です。
直接は使わず、`omochabox` クレート経由(`omochabox::rules`)で使います。

`#[rules]` を付けたモジュールの `#[rule(command)]` / `#[rule(on_step, order = N)]` 関数から、
`Command`(enum)・`handle`・`COMMANDS`・`ON_STEP`・`parse_command`・`format_command`・`Rules` を生成します。
シグネチャが規約に合わなければコンパイルエラーになります。

使い方は[リポジトリの README](https://github.com/lovelygenerator/omochabox/blob/main/README.ja.md)を見てください。

## ライセンス

MIT OR Apache-2.0 のどちらかを選んで利用できます。

## リポジトリ

https://github.com/lovelygenerator/omochabox
