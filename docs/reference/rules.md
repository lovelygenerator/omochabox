# ルールの宣言

[リファレンスの目次](README.md)

`#[omochabox::rules]` の書き方と生成されるもの、`derive(Arg)`、集約の持ち方、乱数を決める。考え方はガイドの [3. 状態・コマンド・イベント](../guide/03-rules.md) と [4. 時間の進め方](../guide/04-time.md)。

## ルール集合

1つの集約に対するルールを、`#[omochabox::rules]` を付けた1つのモジュールに書く。

```rust
#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn light(state: Bomb, fuse: u32) -> Outcome { /* … */ }

    #[rule(on_step, order = 1)]
    pub fn burn(state: Bomb) -> Outcome { /* … */ }
}
```

### 属性

| 属性 | 関数の形 | 個数 | 働き |
|---|---|---|---|
| `#[rule(command)]` | `fn(状態, 引数...) -> Outcome` | いくつでも | 外から与える操作 |
| `#[rule(command, staging)]` | 同じ | いくつでも | 台本・テストの局面を作るためだけのコマンド(仕込み) |
| `#[rule(on_step, order = N)]` | `fn(状態) -> Outcome` | いくつでも | 毎ステップ、`order` の昇順に適用する |
| `#[rule(on_step, order = N, always)]` | 同じ | いくつでも | `step_when` が偽でも動く |
| `#[rule(step_when)]` | `fn(&状態) -> bool` | 1つまで | `on_step` を動かす条件 |
| `#[rule(guard)]` | `fn(&状態, &Command) -> Option<イベント>` | 1つまで | 全部のコマンドの前の共通の判定 |
| `#[rule(status)]` | `fn(&状態) -> omochabox::Status` | 1つまで | 進行の状態(入力待ち・決着) |
| `#[rule(clock)]` | `fn(&状態) -> Option<u64>` | 1つまで | ゲームの中の時刻 |

コマンドの台本での名前は関数名である。`#[rule(command, name = "…")]` で変える。

### 関数の形

- ルールは純粋関数で書く。状態を値で受け取り、新しい状態とイベントを返す。
- ルールは inline の `mod` に書く。proc-macro は別ファイルのモジュールを読めない。
- `Outcome` は `omochabox::Outcome<状態, イベント>` の別名にする。
- コマンドの引数は `名前: 型` の値渡しにする。型は `FromStr` と `Display` を実装する。台本と通信で読み書きするためである。
- コマンドの引数の型は `Copy` でなくてよい(`String` も使える)。`Command` に求めるのは `Clone` である。
- ステップのルールは引数を取らない。

### 仕込みのコマンド

- `CommandSpec::staging` が真になる。
- `Fuzz` の生成漏れの検査と、`Coverage` の網羅の対象から外れる。
- CLI の `--commands` では別の見出しに出る。
- 適用のしかたはほかのコマンドと同じである。

### `step_when`

- マクロは `always` でない各 `on_step` を包む。条件が偽なら、そのルールは状態を変えず、イベントも出さない。
- 条件はルール1つごとに、その時点の状態で調べる。前のルールで決着したら、後のルールは動かない。
- 包んだ関数が `ON_STEP` の `apply` になる。`Fuzz`・台本・`Lookahead` のどこから呼んでも同じ結果になる。

### `guard`

- `Rules::handle` は、コマンドを振り分ける前に `guard` を呼ぶ。
- `Some(イベント)` なら、状態を変えずにそのイベント1つを返す。
- 仕込みのコマンドにも当たる。通すコマンドは `match command` で `None` を返す。
- ルール関数を直接呼んだときは `guard` を通らない。

### コンパイルエラー

| 書いたもの | 直し方 |
|---|---|
| 参照の状態・`self`・ジェネリクス・async・unsafe | 値渡しの `fn` にする |
| 重複した `order` | 番号を分ける |
| 重複したコマンドの名前 | `name = "…"` で変える |
| 台本の組み込みの語と同じコマンドの名前 | `name = "…"` で変える([台本の書式](scenario.md)の「組み込みの語」) |
| `command` に付けた `order`、`command` 以外に付けた `name`・`staging` | 属性を外す |
| 2つ目の `step_when`・`guard`・`status`・`clock` | 1つにまとめる |
| ほかのルールと違う状態の型・戻り値の型 | そろえる |

## `Outcome` の組み立て

`Outcome` は、新しい状態と、起きたイベントの列を持つ。

| 書き方 | 結果 |
|---|---|
| `Outcome::unchanged(state)` | イベントなし |
| `Outcome::only_event(state, e)` | イベント1つ |
| `.then(rule)` | 続けて `S -> Outcome<S, E>` を適用し、イベントを後ろにつなげる |
| `.map_state(f)` | 状態を写す |
| `.map_events(f)` | イベントを1つずつ写す |
| `.collect_into(&mut events)` | イベントを `Vec` に足し、状態を返す |

- 集約のフィールドや入れ子のルール集合の結果を全体へ戻すときは、`map_events` と `map_state` を組で使う。例はチュートリアル第4回の `delegate`。
- `collect_into` は、テストで状態を受け渡しながらイベントを集めるときに使う(`s = Rules::step(s).collect_into(&mut ev);`)。

## 診断値(`Traced`)

1コマンドの中で数えた値(連鎖の段数など)を、テストにだけ渡す。

- コマンドの戻り値を `omochabox::Traced<状態, イベント, 診断値>` にし、`Traced::new(outcome, diag)` で返す。`Traced` を返せるのはコマンドだけである。
- 診断値は状態にもイベントにも載らない。ログ・台本・ランタイムには出ない。
- `Rules::handle` は診断値を捨てる。`Rules::handle_traced` は診断値も返す。
- 診断値の型は、ルール集合で1つにする(`RuleSet::Diag`)。型は `Default + Clone + Debug` を実装する。
- `Traced` を返さないコマンドの診断値は `Diag::default()` である。`Traced` を返すコマンドがなければ、`RuleSet::Diag` は `()` になる。
- 値がイベントから分かるときは、診断値にせずイベントから数える。

テストでの受け取り方は[テスト補助](testing.md)の「診断値」。

## 生成されるもの

`#[rules]` は、モジュールに `Command` と `Rules` を生成する。モジュールに自由関数は作らない。

| 生成物 | 内容 |
|---|---|
| `Command` | コマンドの enum。列挙子は台本の名前を UpperCamelCase にしたもの |
| `Rules` | `omochabox::RuleSet` の実装。下の項目を持つ |
| `Rules::handle` | `Command` を対応するルール関数へ振り分ける |
| `Rules::COMMANDS` | コマンド名・引数名・仕込みか(`staging`)の一覧 |
| `Rules::ON_STEP` | ステップのルールを `order` の順に並べた表 |
| `Rules::parse_command` / `format_command` | 名前と引数の文字列から `Command` を読む・`Command` を1行に書く |
| `Rules::step(state)` | `ON_STEP` を順に適用する(既定の実装) |
| `Rules::is_staging(command)` | 仕込みのコマンドか(既定の実装) |
| `Rules::parse_line(line)` | `format_command` の1行を読む(既定の実装) |

- 引数のあるコマンドは `Command::Light { fuse: 3 }`、引数のないコマンドはユニットの `Command::Toggle` になる。
- `#[rule(command, name = "use")] fn use_item` の列挙子は `Command::Use` になる。
- `Rules` の項目を呼ぶ側は `use omochabox::RuleSet;` を書く。
- 生成コードは `::omochabox::rule::…` を参照する。`omochabox` を別名で使うときは `#[rules(crate = path)]` で指定する。

## `derive(Arg)`

コマンドの引数の型に、台本での読み書きを生成する。形は3つある。

```rust
#[derive(omochabox::Arg, Clone, Copy, PartialEq)]
pub enum Dir { #[arg(alias = "u")] Up, #[arg(alias = "d")] Down }

#[derive(omochabox::Arg, Clone, Copy, PartialEq)]
#[arg(prefix = "p", offset = 1, max = MAX_PLAYERS)]
pub struct Seat(u8);

#[derive(omochabox::Arg, Clone, Copy, PartialEq)]
pub enum Role { Spectator, Seat(Seat) }
```

| 形 | 生成するもの | `omochabox::Arg`(`ALL`・`arg_name()`) |
|---|---|---|
| 単位の列挙子だけの enum | `FromStr`・`Display`・`Debug` | 実装する |
| 値を1つ包む列挙子を持つ enum | 同じ | 実装しない(全部の値を並べられない) |
| 整数を1つ持つタプル構造体(`prefix` を付ける) | 同じ | 実装しない(値の一覧がない) |

`Debug` は `Display` と同じ台本の名前を出す。jsonl の値と状態ハッシュにも、台本と同じ語が出る。`derive(Debug)` は一緒に付けない。

### 指定

| 指定 | 付ける所 | 働き |
|---|---|---|
| `#[arg(name = "…")]` | 列挙子 | 名前を変える。既定は列挙子名の snake_case |
| `#[arg(alias = "…")]` | 列挙子(複数可) | 読むときだけの別名。書き出しは名前 |
| `#[arg(what = "…")]` | 型 | エラーに出す型の呼び名。既定は型名 |
| `#[arg(prefix = "u")]` | タプル構造体 | 番号の接頭辞 |
| `offset = 1` | `prefix` と一緒に | 内部の 0 を `p1` と表す |
| `min = 1` / `max = 定数` | `prefix` と一緒に | 表記の範囲(両端を含む)。`min` の既定は `offset` |

### 列挙

- 名前に空白・`"`・`\`・`#` は使えない。名前と別名の重複はコンパイルエラーになる。
- 値を包む列挙子は、中身の型の `FromStr` / `Display` で読み書きする。
- 値を包む列挙子があるとき、読む側は列挙子の名前と別名を先に見る。合わなければ、値を包む列挙子を宣言の順に試す。
- 型に直接メソッドを足さないので、型の `name()` などとぶつからない。
- 読めないときは `ParseKeyError { what, input }` を返す。

### 接頭辞つきの番号

- `prefix = "u"` の型は、`u3` と `3` のどちらも読み、`u3` と書く。
- 符号・空白・先頭の 0(`u03`)は読まない。
- `min` から `max` の範囲の外は読まない。

## 集約の持ち方

- 状態全体を1つの値で持つ。
- 複数の個体にまたがる判断(索敵・攻撃先の選択など)は、集約のメソッドに置く。
- 個体ごとのルールは個体の純粋関数として書き、全体の集約から委譲してよい。個体のルールは全状態の総当たりで検証できる。
- リアルタイムの題材は、座標を整数で持ち、シード付きの乱数を使う。
- リアルタイムの題材の相互作用は、同時に解決する。ステップ開始時点の状態で全員の判断を決めてから、まとめて適用する。

## 乱数

状態に `omochabox::Rng` を持たせる。生成器は xoshiro256++ で、状態は `u64` 4つである。

| 関数 | 結果 |
|---|---|
| `Rng::new(seed)` | SplitMix64 で状態を展開する。`Default` はシード 0 |
| `next_u64()` | 次の 64bit |
| `below(n)` | `0..n`。Lemire の方式で偏りなく写す |
| `index(n)` | `0..n` の添字 |
| `range(lo, hi)` | 両端を含む整数。`below` と同じ写し方 |
| `chance(num, den)` / `percent(p)` | 確率の判定 |
| `pick` | 1つを選ぶ |
| `shuffle` | Fisher–Yates。後ろから `index(i + 1)` と入れ替える |
| `jump()` | 2^128 回分進める。重ならない列を作る |
| `state()` / `from_state` | 保存と復元 |

- `Rng` は `Copy` と `Wire` を実装する。
- 生成する列は、版をまたいで変えない。期待ログと保存したリプレイが、乱数の列に依存するためである。
- `new(seed)` は、yomi と `rand_xoshiro` の `seed_from_u64` と同じ列を出す。
- `range`・`pick`・`shuffle` は、同じシードから、yomi の `random`・`choose`・`shuffle` と同じ値になる。`omochabox-yomi` のテストで確かめている。
- `omochabox_runtime::testing::Rng` は、テストの操作列を作る別の生成器(xorshift)である。ルールには使わない。

### `Reseed`

先読みの遊び手から乱数の未来を隠すための、任意のトレイトである。ルール集合の型に `reseed(&mut State, seed)` を実装する。

- 入れ替えるのは、遊び手が知りえない乱数だけにする。
- 混ぜ終えた山札のように、乱数からすでに作った未来も、`reseed` の中で作り直す。
- ルールの実行(台本・`Fuzz`・ランタイム)は `Reseed` を使わない。実装しても期待ログは変わらない。

使う側は[テスト補助](testing.md)の「先読み」。
