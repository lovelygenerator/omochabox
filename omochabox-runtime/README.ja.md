# omochabox-runtime

[English](https://github.com/lovelygenerator/omochabox/blob/main/omochabox-runtime/README.md) | 日本語

[`omochabox`](https://crates.io/crates/omochabox) で書いたルールを実行し、外周を組むクレートです。ルールは書きません。

- `Runtime`: ルールを実行して状態を保存するアダプタ(標準は `ValueRuntime`)。`Recorded` と `replay` でコマンド列から再現できる
- 台本(`.scn`)・実行ログ(テキスト / JSON Lines)・CLI(`cli::main`)
- `testing::Fuzz`: 固定シードのランダム操作列で不変条件と決定論を確かめるテスト補助
- `diagram::Diagram`: ルールから状態遷移図(Mermaid)を生成
- `sync`: オンライン対応の土台(コマンドの並び順規則・状態ハッシュ・スナップショット)

使い方の全体(5分で試す)は[リポジトリの README](https://github.com/lovelygenerator/omochabox/blob/main/README.ja.md)を見てください。

## ライセンス

MIT OR Apache-2.0 のどちらかを選んで利用できます。

## リポジトリ

https://github.com/lovelygenerator/omochabox
