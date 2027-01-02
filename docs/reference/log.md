# ログの形式と役割

[リファレンスの目次](README.md)

ログの3つの形式、表示(`Narrate`)、役割と見え方(`Visibility`)を決める。考え方はガイドの [9. ログを読む](../guide/09-log.md) と [6. 隠れ情報と役割](../guide/06-visibility.md)。

## 形式

| 形式 | 向き | 中身 |
|---|---|---|
| `text` | 人 | ステップの見出し・操作・イベント(`・`)・状態(`→`) |
| `brief` | 人(長い台本) | `text` から、イベントを出さなかった操作の行を省いたもの |
| `jsonl` | AI・ツール | 1行に1レコード |

形式の選び方は [CLI](cli.md) の「優先順位」。

### 枠の言葉

- 枠(行番号・折りたたみ・決着の行)と誤りの文は、既定では英語で出す。環境変数 `OMOCHABOX_LANG` が `ja` で始まるときは日本語で出す。プログラムからは `omochabox::Lang` で選ぶ。
- イベントと状態の文言(`Narrate`)と `jsonl` の項目は、言葉によらず同じである。
- `testing::assert_snapshots` は、環境変数によらず英語の枠で比べる。

| 英語(既定) | 日本語 |
|---|---|
| `(line 5, 3/1000)` | `(行5 3/1000)` |
| `… same line, 49 times (line 1, 2-50 of 50)` | `… 同じ行が 49 回(行1 2〜50/50)` |
| `■ finished: clear (stars=2)` | `■ 終了: clear(stars=2)` |
| `line 3: …`(誤り) | `3行目: …` |

### text

- 見出しは、見せるイベントが起きたステップだけに出す。`step N`・`step until finished`・`advance`・`@T` で進めたときも同じである。
- 見出しの数は、外周のステップ数である。ルール集合が `#[rule(clock)]` で時刻を返すときは、その時刻を出す。
- 見出しの呼び名は `Narrate::STEP` で決める。
- `repeat` で繰り返した行には、行番号の後に何回目かを付ける(`line 5, 3/1000`)。入れ子なら内側の回数を付ける。

### text の折りたたみ

`repeat` で繰り返した行が同じように続くとき、間の行を1行にまとめる。

| 続き方 | 残す行 | まとめた行の例 |
|---|---|---|
| 同じ中身が2回以上続く | 1回目 | `… same line, K times (line 5, 2-813 of 1000)` |
| 数だけが一定の幅で変わる | 1回目と最後 | `… line with steadily changing numbers, K times (line 3, 2-399 of 401)` |
| 複数行の `repeat … end` | 行の組を単位に、上と同じ | `… same 2 lines, K times (lines 10-11, 2-9 of 10)` |

- 中身は、操作・イベント・状態である。ステップ数は比べない。
- 数だけが変わる区間は、間が2回以上のときにまとめる。
- まとめた行は、残した行から復元できる。

### 決着の行

`Status::Finished` の結果と属性を、1行で出す。

```
■ finished: clear (stars=2 lives=18)
```

- 順位があれば `rank p1>p2=p3` を添える。
- jsonl の `finished` レコードは `"result":"clear","attributes":{"stars":2,"lives":18}` を持つ。順位があれば `ranking` も持つ。
- `result` は短い種類だけにする。数値や文字の値は属性に置く。

### brief

- `show` の行と決着の行は省かない。
- 遊び手の操作列を書き出した、長い台本の期待ログに使う。
- CLI では `--format brief`、コードでは `Format::Brief` を指定する。

### jsonl

| 項目 | 中身 |
|---|---|
| `type` | レコードの種類。`command` / `step` / `event` / `state` / `finished` |
| `tick` | 外周のステップ数 |
| `clock` | `#[rule(clock)]` が返した時刻。返すときだけ付く |
| `value` | イベントの値(`Debug` 表記) |
| `iteration` / `of` | 何回目か / 回数。`repeat` で繰り返した操作だけに付く |

- 折りたたまない。
- イベント名とコマンド名は、安定した識別子である。
- 0.x の間は、`type` の種類と各レコードの項目が増えうる。読む側は知らないものを無視する。

## 表示(`Narrate`)

イベントと状態の文言を決めるトレイトである。ルールのクレートには書かない。

- 表示側のクレートで作った型に実装し、`type Rules` で対象のルール集合を指す。ルール集合の型は別クレートにあり、直接は実装できないためである。
- 文言は `Narrate::event_in(event, state)` で作る。`state` は、そのコマンド・ステップを適用した後の状態である。
- `event_in` の既定は、`Narrate::event(event)` を呼ぶだけである。表示に要る文脈(今の面の番号など)が状態にあるときに上書きする。

### 細かい出来事(`Narrate::minor`)

`Narrate::minor(event, state) -> bool` が真のイベントを、`#!quiet` の台本のログから省く。

- text・brief・jsonl のどれからも省く。
- 既定は偽である。
- `state` は、`event_in` と同じく適用した後の状態である。
- 雑魚の移動や経験値など、毎ステップ起きて筋に関わらないものを真にする。

## 役割と見え方(`Visibility`)

誰に何が見えるかはゲームのルールである。ルール集合の型に、任意のトレイト `omochabox::Visibility` を実装して決める。

| 項目 | 決めること |
|---|---|
| `type Role` | 役割の型(観戦者・各席など) |
| `roles(state)` | 役割の一覧 |
| `event_scope(event)` | イベントの見え方 |
| `command_scope(command)` | コマンドの行の見え方。既定は「仕込みのコマンドは審判だけ、ほかは全員」 |

- 審判は役割に含めない。審判にはすべてが見える。
- `Role` は `#[derive(omochabox::Arg)]` で書く。名前は、台本・CLI・`Status::awaiting_from` と同じ表記になる。

### 見え方(`Scope`)

| 値 | 見える相手 |
|---|---|
| `All` | 全員 |
| `Only(役割の列)` | 並べた役割と審判だけ |
| `Redacted { full, others }` | `full` の役割と審判には元の値、ほかの役割には伏せた値 `others` |

- 伏せた値は、イベントの型そのもので表す(`Stole { card: None }`)。表示も jsonl の `value` も、伏せた値から作られる。
- 仕込みのコマンドから出たイベントは、`event_scope` によらず審判だけに見える。
- 決着の行は全員に出る。
- 操作の行が見えず、その結果のイベントだけが見えるとき、整形ログは見出しだけを出してからイベントを出す。

### 制限

- コマンドの引数だけは伏せられない。引数に隠れ情報を含むコマンドは、`command_scope` で行ごと `Only(出した席)` にする。
- 全員に知らせたいこと(卓の設定など)は、伏せた値のイベントで出す。
- 伏せるのはログと表示までである。`net::Lockstep` の通信では、全員が状態全体を持つ。
- 相手のプログラムからも隠すときは、下の `Observe` と `net::Host` を使う。参加者には見え方とイベントだけが届き、コマンドの引数は渡らない。

### 役割から見た表示(`NarrateAs`)

役割を使う表示の型は、`NarrateAs::state_as(state, role)` を実装する。役割から見た `show` の文言になる。

- 既定の実装はない。
- 登録は `Entry::with_roles::<N>("名前")` で行う。
- CLI では `--as <役割>` で見る。付けなければ、審判としてすべてを出す。
- コードからは `report::run_as` か `Entry::render_as` を使う。

## 観測(`Observe`)

役割から見た状態と、役割が出してよいコマンドを決める、任意のトレイトである。`Visibility` に加えて、ルール集合の型に実装する。

| 項目 | 中身 |
|---|---|
| `type View` | 役割から見た状態。`Clone + PartialEq + Debug` を実装する |
| `view(state, Option<&Role>) -> View` | 見え方を作る。`None` は審判 |
| `may_issue(command, role) -> bool` | 出してよいか。既定は「仕込みのコマンドは誰も出せない、ほかは全部よい」 |

- 使うのは、役割ごとの遊び手([テスト補助](testing.md))と、見え方だけを送る通信([ランタイムと通信](runtime.md))である。
- 役割から見たイベントは、`Visibility::event_as(event, role)` で得る。見えなければ `None`、伏せた値があればその値になる。列をまとめて変えるときは `testing::seen_by` を使う。

## 見え方の書き方(見本の規約)

見本では、見え方の関数を `view(state, Option<Role>) -> View` の1つにまとめる。審判を含む「見る人」の型は、別に作らない。

| 呼ぶ所 | 書き方 |
|---|---|
| `Narrate::state` | `view(state, None)` |
| `NarrateAs::state_as` | `view(state, Some(*role))` |
| 遊び手 | `view(state, Some(自分の役割))` |
| `Observe::view` | この関数を呼ぶだけにする |
