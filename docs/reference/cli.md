# CLI

[リファレンスの目次](README.md)

`omochabox_runtime::cli` で組む CLI の引数と、台本の先頭の指定との優先順位を決める。

## 書式

```
sim <ルール集合> <台本> [--format text|jsonl|brief] [--as <役割> | --referee] [--from <開始局面>] [--expand]
sim <ルール集合> --commands [--format jsonl]
```

| 引数・オプション | 内容 |
|---|---|
| `<ルール集合>` | `Entry` に付けた名前 |
| `<台本>` | 台本のファイル([台本の書式](scenario.md)) |
| `--format` | ログの形式([ログの形式と役割](log.md)) |
| `--as <役割>` | その役割から見たログにする |
| `--referee` | 審判から見る。台本の `#!as` を打ち消す |
| `--from <開始局面>` | 名前つきの局面から始める |
| `--expand` | `repeat` / `def` / `call` / `@+N` を展開した平らな台本を出す |
| `--commands` | ルール集合の説明を出す |

使い方・誤り・ログの枠は英語で出す。環境変数 `OMOCHABOX_LANG=ja` を付けると日本語になる([枠の言葉](log.md#枠の言葉))。

## 組み立て

```rust
fn main() -> std::process::ExitCode {
    omochabox_runtime::cli::main(&[Entry::new::<BombText>("bomb")])
}
```

- 役割を使うルール集合は `Entry::with_roles::<表示の型>("名前")` で登録する。
- 開始局面は `.starts::<表示の型>()` で登録する。役割を使うルール集合は `.starts_as` で登録する。

## `--commands`

- コマンドと引数の名前、毎ステップのルールの一覧を出す。仕込みのコマンドは別の見出しに出す。
- `--format jsonl` を付けると、次の項目を JSON の1行で出す。`Entry::describe_json` も同じものを返す。

| 項目 | 中身 |
|---|---|
| `name` / `step` | ルール集合の名前とステップの呼び名 |
| `commands` | `name`・`params`(`name` と、ソースに書いた `type`)・`staging` |
| `on_step` | `name`・`order` |
| `status` / `clock` | 宣言したか |
| `roles` | 初期状態での役割の名前。`with_roles` で登録していなければ `null` |
| `starts` | 開始局面の名前 |

- 0.x の間は項目が増えうる。読む側は知らない項目を無視する。

## 優先順位

| 指定 | CLI の引数 | 台本の先頭 | 両方あるとき |
|---|---|---|---|
| 見る人 | `--as` / `--referee` | `#!as` | CLI の引数 |
| 形式 | `--format` | `#!format` | CLI の引数 |
| 開始局面 | `--from` | `#!from` | 同じ名前ならその局面。違えばエラー |
| 細かい出来事を省く | なし | `#!quiet` | — |
