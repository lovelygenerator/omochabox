# omochabox-cli

ゲームのメカニクスの**カタログ**です(`cargo omochabox`)。依存はありません(標準ライブラリだけ)。

English: a catalog of game mechanics for [omochabox](https://crates.io/crates/omochabox). Each entry states its rules in plain sentences and defines the terms with the identifiers they map to, so people and AI assistants share one vocabulary for a game. It can search the catalog, add glossary links to Markdown documents, and generate a rules module, an invariant test and a script once from a template.

狙いは、ルールを言葉にして、利用者と生成 AI の認識のずれをなくすことです。各項目は次を持ちます。

- **ルール**: 何が起きるかを文で書いたもの
- **用語**: 名前・別名と、コードの識別子(`State::cooldown` など)の対応
- 使う機能・目的のタグ・見本のありか、足場なら引数

## 入れ方

```sh
cargo install omochabox-cli
```

## 使い方

```sh
cargo omochabox new my-game                     # ゲームのワークスペース(rules・sim・台本・CLAUDE.md・SPEC.md)を作る
cd my-game
cargo omochabox pattern search クールダウン      # 目的・名前・用語から探す(--json で AI 向け)
cargo omochabox pattern show cooldown           # ルール・用語・使う機能・見本・足場の引数
cargo omochabox pattern apply cooldown --name turret --param cooldown=5
                                                # src/turret.rs・tests/turret.rs・scenarios/turret.scn を一度だけ生成
cargo omochabox terms --glossary SPEC.md         # 用語集(カタログと、文書の用語集の表)
cargo omochabox annotate notes.md design.md --glossary SPEC.md --write
                                                # 文書の用語にリンクを付け、末尾に用語の節を付ける
```

- `new` で作ったワークスペースで `pattern apply` を使うと、ルールは `rules/`、台本は `scenarios/<名前>/` に置き、`rules/src/lib.rs` の `pub mod` と `sim/src/lib.rs` の CLI の登録表にも1行ずつ足します。すぐに `cargo run -p my_game_sim -- turret scenarios/turret/turret.scn` で動かせます
- 足場(`pattern apply`)は既存のファイルを上書きしません。生成した後は利用者のコードで、生成し直しません
- `annotate` はコードブロック・インラインのコード・見出し・既存のリンクを変えません。何度かけても同じ結果になります
- 文書の用語集の表(`| 用語 | 識別子 | 説明 |`)を `--glossary` で読み、ゲーム固有の用語もリンクにできます

ライブラリとしても使えます(`omochabox_cli::search`・`Glossary`・`scaffold::generate`)。詳しくは [カタログのリファレンス](../docs/reference/catalog.md)。

## ライセンス

MIT または Apache-2.0 のどちらか(利用者が選べます)。
