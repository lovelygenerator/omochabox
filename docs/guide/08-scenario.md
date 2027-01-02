# 8. 台本

[目次](README.md) / 前: [7. 決定論](07-determinism.md) / 次: [9. ログを読む](09-log.md)

台本(`scenarios/*.scn`)は、ルールを動かすための操作の列です。CLI で流してログを読み、期待ログと比べてテストにします。

```sh
cargo run -p tutorial-frog -- frog examples/tutorial/01-frog/scenarios/road.scn
```

## 8.1 1行1操作

| 行 | 意味 |
|---|---|
| `<コマンド名> [引数...]` | コマンドを当てる(`hop up`・`bid p2 9`) |
| `step` / `step N` | 1 / N ステップ進める(`turn` も同じ) |
| `show` | 状態を出す(`Narrate::state` の文言) |
| `@T <操作>` | T ステップ目まで進めてから操作する。操作を書かなければ進めるだけ |
| `@+N <操作>` | 今から N ステップ進めてから操作する |
| `# …` | コメント |

```
# 時間切れ: 何もしないで待つと 200 ティックで死ぬ
start 1
step 199
show
step
show
```

空白を含む引数は `"…"` で囲みます(`\"` と `\\` でエスケープ)。読めない行は、行番号つきのエラーになります。

## 8.2 止まる条件つきの進め方

進めるステップ数が状態で決まるときに使います。`#[rule(status)]` が要ります。

| 行 | 止まるところ |
|---|---|
| `advance` | 入力待ちか決着 |
| `step until awaiting max N` | 入力待ちか決着 |
| `step until finished max N` | 決着 |
| `step until clock T max N` | ゲームの時刻 ≥ T・入力待ち・決着のどれか(`#[rule(clock)]` が要る) |

`max N` は必須で、N ステップを超えるとエラーになります。

## 8.3 繰り返しと束

| 書き方 | 意味 |
|---|---|
| `repeat N` … `end` | 間の行を N 回(ブロックの入れ子はなし) |
| `repeat N <操作>` | 1行を N 回(`def` やブロックの中にも書ける) |
| `def 名前` … `end` と `call 名前` | 行の束を定義して呼ぶ(引数なし。`call` は `def` より後) |

```
# 残りの5品は全員が見送る
repeat 5
bid p1 0
bid p2 0
bid p3 0
step
end
```

これらは読むときに平らな列へ展開されます。展開の結果は `--expand` で見られます。

```sh
cargo run -p tutorial-auction -- auction examples/tutorial/03-auction/scenarios/tie.scn --expand
```

展開後の行数は最大 10 万行です。

## 8.4 先頭の指定

最初の操作より前に、`#!` で始まる行で台本の扱いを決めます。

| 指定 | 意味 |
|---|---|
| `#!from 名前` | 名前つきの開始局面から始める(`Starts`。[第4回](02-4-errand.md)) |
| `#!as 役割` | その役割から見たログにする([第2回](02-2-duel.md)) |
| `#!format brief` | 何も起きなかった操作の行を省く |
| `#!quiet` | 細かい出来事(`Narrate::minor`)を省く |

CLI の `--from` / `--as` / `--format` を付けたときはそちらが優先し、付けなかったときに台本の指定が効きます。スナップショットのテストも台本の指定どおりに流すので、見る人や形式をファイル名で決める必要はありません。

## 8.5 台本を第二の言語にしない

台本には、変数・`if`・`while`・状態を読む表明を入れません。台本は「平らなコマンド列に展開できる書き方」にとどめます。

- 長い待ち: `repeat` と `@+N`、止まる条件つきの `step until …`
- 途中の局面: `#!from`(局面はゲーム側の関数で作る)
- 状態を見て操作を変えたい: 台本ではなく遊び手(`Policy`)に書き、操作列を `FuzzRun::scenario` で台本にする([11.4](11-policy.md#114-遊び手の操作列を台本にする))
- 状態を確かめたい: 台本ではなくテスト(不変条件・単体テスト)に書く

こうしておくと、台本はいつでも同じ操作の列で、ログが決定論的に決まります。

## 8.6 使えるコマンドを調べる

```sh
cargo run -p tutorial-auction -- auction --commands
```

```
commands:
  start players seed
  bid seat amount
rules applied every step (品):
  10. open
```

仕込みのコマンド(`staging`)は別の見出しに出ます。台本の組み込みの語(`step` `turn` `show` `advance` `repeat` `def` `call`)はコマンド名にできません。

## やりたいこと別の見本

- 台本のテスト: `examples/tips/scenario-test`

## 次へ

[9. ログを読む](09-log.md)では、台本を流して出たログの読み方を説明します。
