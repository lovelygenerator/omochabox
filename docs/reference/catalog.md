# カタログ(`omochabox-cli`)

[リファレンスの目次](README.md)

ゲームのメカニクスの一覧と、それを使う道具 `cargo omochabox` の使い方を決める。ルールを言葉にして、利用者と生成 AI の認識をそろえるために使う。

```sh
cargo install omochabox-cli
cargo omochabox pattern list
```

カタログの用語は、ゲームの共通の言葉(ユビキタス言語)として、仕様・会話・コードで使える。

## 項目

| 種類 | 意味 | 例 |
|---|---|---|
| 足場(pattern) | 命名が要るルール。`pattern apply` でルール・テスト・台本を一度だけ生成する | `state-machine`・`cooldown`・`resource` |
| 機能(feature) | フレームワークの機能の使い方 | `ignored`・`turn`・`hidden-info`・`seeded-random`・`simultaneous`・`rollback` |
| 部品(part) | `omochabox-kit` の部品 | `grid`・`random-streams`・`agenda` |

各項目は次を持つ。

- 識別子・名前・別名・要約
- ルール(文の列)
- 用語(名前・別名・識別子・意味)
- 使う機能・目的のタグ・見本のありか
- 引数(足場だけ)

## 見る・探す

| コマンド | 出すもの |
|---|---|
| `cargo omochabox pattern list` | 一覧 |
| `cargo omochabox pattern show <id>` | 項目の中身 |
| `cargo omochabox pattern search <語>...` | 語をどれも含む項目。語がなければ全部 |

- `--json` を付けると、1行の JSON で出す。
- 検索の結果は、当たった場所の順に並べる。名前・識別子・別名、タグ、用語、本文の順である。

## ゲームのワークスペースを作る(`new`)

```sh
cargo omochabox new my-game [--omochabox-path <omochabox のリポジトリ>]
```

AI 向けの指示書の雛形([GAME_CLAUDE.md](../templates/GAME_CLAUDE.md))の「構成」と同じワークスペースを作る。

| ファイル | 中身 |
|---|---|
| `Cargo.toml` | workspace(`rules`・`sim`)。omochabox と omochabox-runtime の版をここで決める |
| `CLAUDE.md` / `SPEC.md` | 指示書の雛形(名前を当て、使い方の注釈を消したもの)と、設計書の雛形 |
| `rules/` | ルールのクレート `<名前>_rules`。決定論の `clippy.toml` と `#![deny(clippy::float_arithmetic)]` つき |
| `sim/` | 表示と CLI のクレート `<名前>_sim`。登録表 `ENTRIES` と、台本のスナップショットのテスト |
| `scenarios/` | ルール集合ごとの台本と期待ログ |

- 名前は、ディレクトリの名前になる。英小文字で始め、英小文字・数字・`_`・`-` だけを使う。
- 既存のファイルがあれば、何も書かない。
- omochabox の版は、このツールと同じ minor になる。
- `--omochabox-path` を付けると、crates.io の版の代わりに、リポジトリの中のクレートを path で使う。
- `rules/` の依存は omochabox だけである。runtime はテストだけで使う。
- 実行は `cargo run -p <名前>_sim` で行う。

## 足場を生成する(`pattern apply`)

```sh
cargo omochabox pattern apply state-machine --name door \
  --param states=closed,open,locked \
  --param transitions=open:closed>open,close:open>closed,lock:closed>locked,unlock:locked>closed
```

| 生成するもの | 単独のクレート | `new` で作ったワークスペース |
|---|---|---|
| ルール(`#[rules]` のモジュール) | `src/<名前>.rs` | `rules/src/<名前>.rs` |
| テスト(`Fuzz` の不変条件と手書きの例) | `tests/<名前>.rs` | `rules/tests/<名前>.rs` |
| 台本 | `scenarios/<名前>.scn` | `scenarios/<名前>/<名前>.scn` |

| オプション | 内容 | 既定 |
|---|---|---|
| `--name` | 生成するものの名前 | なし |
| `--param` | 足場の引数 | なし |
| `--dir` | 書き込むクレート | 今のディレクトリ |
| `--crate` | テストが `use` するクレート名 | `Cargo.toml` の `name` |
| `--dry-run` | 書かずに表示する | — |

- `<名前>` は小文字の snake_case である。Rust の予約語と、台本の組み込みの語は使えない。
- 既存のファイルがあれば、何も書かない。
- 生成した後は利用者のコードである。生成し直しはしない。
- 生成物は、決定論・`Ignored`・日本語のテスト名の規約に従う。

### 登録

- 単独のクレートでは、`src/lib.rs` があれば `pub mod <名前>;` を足す。
- `new` で作ったワークスペースでは、次の目印の前に足す。目印の行を消すと足さない。

| ファイル | 目印 | 足すもの |
|---|---|---|
| `rules/src/lib.rs` | `// omochabox: modules` | `pub mod`(名前の順) |
| `sim/src/lib.rs` | `// omochabox: entries` | `DebugText` で表示するルール集合 |

### 状態機械の `transitions`

- `コマンド:元>先` をカンマで区切って並べる。
- 同じコマンドで、同じ元から2つの先へは移れない。
- 全部の状態から移れるコマンドには、「効かない」の腕を作らない。

代表的な引数で生成したものは `examples/misc/patterns` にある。`omochabox-cli` のテストが、生成し直した中身と比べる。

## 用語集(`terms`)

```sh
cargo omochabox terms --glossary examples/game/rts/skirmish/SPEC.md
```

カタログの用語と項目の名前に、`--glossary` で渡した文書の用語集の表を足して出す。

- 読むのは、見出しの1列目が `日本語` か `用語`、2列目が `識別子` の表だけである。
- `名前(別名)` と `A / B` は、別名として読む。
- 同じ名前は、文書の側を使う。

## 文書への用語リンク(`annotate`)

```sh
cargo omochabox annotate docs/story.md docs/design.md --glossary SPEC.md --write
```

文書の用語を `[用語](#用語-名前)` のリンクにし、末尾に `## 用語` の節を付ける。

- リンクにするのは、用語の最初の出現である。`--all` を付けると全部になる。
- 長い用語を先に当てる。
- `## 用語` の節には、使った用語の説明を並べる。
- コードブロック・インラインのコード・見出し・既存のリンク・HTML のタグは変えない。
- 用語の節は目印(`<!-- omochabox:terms -->`)で囲む。かけ直すと置き換えるので、何度かけても同じ結果になる。
- `--write` を付けなければ、書かずに出す。複数の文書は `===== 文書` で区切る。

## ライブラリとして使う

| 関数・型 | 中身 |
|---|---|
| `omochabox_cli::CATALOG` / `find` / `search` | カタログの表と検索 |
| `omochabox_cli::Glossary` | 用語集(`builtin` / `add_markdown` / `annotate`) |
| `omochabox_cli::scaffold::generate` | 足場の生成(書き込みはしない。`File { path, body }` の列) |
| `omochabox_cli::project` | ワークスペースの雛形 `new_project`、置き場所 `Layout::place`、登録 `add_module` / `add_entry` |
