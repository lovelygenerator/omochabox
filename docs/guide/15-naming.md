# 15. 命名と安定性

[目次](README.md) / 前: [14. ルールの設計指針](14-design.md) / 次: [16. AI と一緒に作る](16-ai.md)

名前を後から変えると、期待ログや計測のスクリプトが動かなくなります。この章では、先に決めておく名前と、その付け方を説明します。

## 15.1 集計に使う名前は安定した識別子にする

次の名前は、ログ・期待ログ・計測のスクリプトから参照されます。一度決めたら気軽に変えません。

| 名前 | 使われるところ |
|---|---|
| 結果のラベル(`clear` / `gameover` / `p1_win` / `draw`) | `Tally` の集計・`Coverage::assert_results`・jsonl |
| 属性の名前(`score` / `lives` / `cause`) | `Tally::label_with`・属性の分布・jsonl |
| コマンド名(`hop` / `play` / `bid`) | 台本・通信の1行・`--commands` |
| イベントの種類と `Ignored` の理由 | 期待ログ・`Coverage` のラベル・jsonl |
| 役割の名前(`spectator` / `p1`) | `#!as` / `--as`・`Status::awaiting_from` |

## 15.2 結果のラベルに値を詰めない

結果のラベルは**短い種類だけ**にします。数値や文字の値は属性に添えます。

```rust
// 良い: 種類と属性を分ける
omochabox::Status::finished("clear")
    .attr("score", 1230)
    .attr("lives", 2)

// 避ける: ラベルに値を詰める(数えるときに文字列を解析することになる)
omochabox::Status::finished("clear:score=1230,lives=2")
```

勝ち負けのない順位のゲームでは、ラベルは1種類(`finished`)になり、順位は `ranked` に渡します(第3回)。

## 15.3 台本の表記は snake_case

- コマンド名・列挙の値は snake_case で書きます(`already_played`・`not_in_hand`)。`derive(Arg)` の既定です
- 表記を変えたいときは `#[arg(name = "…")]`、読むときだけの別名は `#[arg(alias = "u")]` です
- 番号は接頭辞つき(`p1`・`u3`)。内部の 0 を `p1` にするなら `offset = 1` です
- `derive(Arg)` は `Debug` も台本の表記で作ります。jsonl の値・`show`・状態ハッシュに、台本と同じ語が出ます
- 台本の組み込みの語(`step` `turn` `show` `advance` `repeat` `def` `call`)はコマンド名にできません。ぶつかったら `name = "…"` で変えます(第5回の `turn` → `steer`)
- `Command` の列挙子も、台本の名前から作られます。`#[rule(command, name = "use")] fn use_item` は `Command::Use` です

## 15.4 ログの項目は増えうる

0.x の間、ログ(text・jsonl)の項目は増えることがあります。ログを読む道具は、**知らない項目を無視する**ように書いてください。項目の意味や名前を変えるときは CHANGELOG に書きます。

## 15.5 期待ログは仕様の一部

- 期待ログ(`*.expected.txt`)は、出力を目で確かめてから `BLESS=1` で書き直します。テストを通すためだけに書き直しません
- 期待ログの差分は、コミットの前に読みます。意図しない行の変化は、ルールか表示の変化です
- 長い台本の期待ログは、文字列で間引かず、`#!quiet`(細かい出来事を省く)と `#!format brief`(何も起きなかった操作の行を省く)で短くします

## 次へ

[16. AI と一緒に作る](16-ai.md)では、設計書から検証までを AI と進める流れを説明します。
