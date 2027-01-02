# coverage: 全コマンド・全イベント・全理由・全結果が使われたか確かめる

**やりたいこと**: テストと台本で、全部のコマンド・イベントの種類・受け付けない理由・決着の結果が一度は出たかを確かめたい。

**使う機能**: `testing::Coverage`(`labeler`・`add_runs`・`run_scenario`・`add_events`・`assert_all_commands`・`assert_events`・`assert_labels_each`・`assert_results`)・仕込みのコマンド `#[rule(command, staging)]`

## 読む順

1. src/lib.rs(理由の列挙 `Reason` は `derive(Arg)`。仕込みの `set_code`)
2. tests/coverage.rs(Fuzz・台本・手書きのテストを足し合わせる)

## 試す

```sh
cargo test -p tip-coverage
```

## ポイント

- イベントの種類(`Event::Wrong { .. }` なら `Wrong`。`Debug` 表記の先頭の名前)は何もしなくても数え、`assert_events` で確かめる。種類より細かい区別(理由ごと・包んだイベントの中身)はラベルで数える。
- ラベルは最初に `labeler` で1回だけ登録する。どの入口のイベントも同じ関数で数える。
- 理由の列挙を `derive(Arg)` にすると、`assert_labels_each(Reason::ALL, …)` で全部の理由を並べられる(書き忘れが出ない)。
- 仕込みのコマンド(`staging`)は `assert_all_commands` の対象から外れる。
- テストのファイルをまたいで合算はできないので、網羅のテストは1本にまとめる。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
