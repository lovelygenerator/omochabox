# command-args: 引数つきのコマンド

**やりたいこと**: コマンドに数・列挙・空白を含む文字列を渡したい。台本やログに書いた1行と、コマンドを相互に変換したい。

**使う機能**: `#[rule(command)]` の引数 / `FromStr` と `Display`(列挙は `#[derive(omochabox::Arg)]`)/ `RuleSet::format_command` と `parse_command` / `omochabox::split_line`・`quote_arg`

## 読む順

1. src/lib.rs(`Mode` の `#[derive(Arg)]`、4つのコマンド)
2. tests/commands.rs(読み方・エラー・往復)

## 試す

```sh
cargo test -p tip-command-args
```

## ポイント

- 引数の型に求めるのは `FromStr`(`Err` が `Display`)と `Display`。往復できる対にする。列挙なら `#[derive(omochabox::Arg)]` が両方と `Debug`(同じ名前)・全部の値 `ALL` を作る(`derive(Debug)` は付けない)(`ALL` を使うときは `use omochabox::Arg;`)。
- 引数なしのコマンドは `Command::Clear` と書く。
- 空白・`"`・`\`・`#`・空文字は `"…"` で囲まれる。自分で `format!` せず `format_command` を使う。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
