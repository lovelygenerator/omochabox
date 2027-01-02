# テスト補助

[リファレンスの目次](README.md)

`omochabox_runtime::testing` と状態遷移図の使い方・規則を決める。考え方はガイドの [10. テストを組み立てる](../guide/10-test.md) と [11. 遊び手と計測](../guide/11-policy.md)。

| やりたいこと | 使うもの |
|---|---|
| ルール関数を1つずつ確かめる | 単体テスト(テスト名は日本語の仕様文) |
| 小さな状態空間を全部確かめる | 取りうる全状態 × 全コマンド・ステップのルールの総当たり |
| 大きな状態空間で不変条件を確かめる | `Fuzz` |
| 手書きの例を進める | `Driver` |
| テストの抜けを見つける | `Coverage` |
| 台本のログを固める | `assert_snapshots`(下の「スナップショット」) |
| 数値の調整の材料を集める | `Tally`・`Choices`・`Matchup`・`Seating`・`Swing`・`Reach`(下の「計測」) |
| 状態のつながりを見る・詰みを探す | `Diagram` |

不変条件(`check`)は仕様そのものとして扱い、変更時はレビューする。

## ランダム操作列(`Fuzz`)

固定シードの操作列を流し、操作のたびに不変条件を確かめる。

```rust
Fuzz::<Rules>::new()
    .seeds(1..=200)
    .steps(50)
    .command(|rng, _| Command::Light {
        fuse: rng.below(4) as u32,
    })
    .check(check)
    .run();
```

### 不変条件

- `check(before, after, events)` は、操作の前後の状態とイベントを受け取る。崩れたら `Err(理由)` を返す。
- `check_op(op, before, after, events)` は、直前の操作も受け取る。操作は `Op::Command(&c)`・`Op::Rule(名前)`・`Op::Step` のどれかである。
- `Op` は `non_exhaustive` である。`match` には `_` の腕が要る。
- ステップの不変条件は、ステップのルール1つごとに確かめる。`check_each_rule(false)` を付けると、ステップ全体の後に1回だけ確かめる。
- `check_op` に実行の履歴は渡さない。一部の実行だけ厳しく確かめるときは、生成関数と不変条件を変えた `Fuzz` を別に流す。

### 失敗の報告

- シード・手数・操作・直前の状態・履歴を出す。
- 崩れた操作までを最小化した再現手順を添える。形はコマンドの1行と `step N` である。
- 最小化は、同じシードの初期状態から流し直し、どれかの不変条件が崩れる範囲で操作を取り除く。流し直しは最大 2,000 回である。
- `stop_on_finished` を付けたときは、最小化でも決着の後は流さない。
- 最小化は `shrink(false)` で止める。

### 標準で行う検査

| 検査 | 内容 | 止め方 |
|---|---|---|
| 生成漏れ | `command` の関数が一度も生成しなかったコマンドがあれば失敗する | コマンドごとに `uncovered(["start"])` |
| 決定論 | 各シードを2回流し、操作列・イベント・最後の状態(`Debug` 表記)の一致を確かめる | `determinism(false)` |
| コマンドの往復 | `format_command` → `parse_line` で読み直した値の `Debug` 表記が、元と同じかを確かめる | `round_trip(false)` |

- `uncovered` は、`from_start` の局面から出せないコマンドを外すために使う。ない名前を渡すと panic する。
- `Fuzz::policy` で遊び手を渡したときは、生成漏れを検査しない。遊び手は一部のコマンドしか使わないためである。
- 境界の値の往復を手で確かめるときは、`testing::assert_round_trip::<R>(command)` を使う。

### 始めの局面と進め方

| 指定 | 働き |
|---|---|
| `Fuzz::new()` | `Default` の状態から始める |
| `Fuzz::from_start(関数)` | 関数が作った局面から始める |
| `command(関数)` | 乱数と状態からコマンドを作る |
| `policy(遊び手)` | 遊び手に操作を選ばせる(下の「遊び手」) |
| `commands_per_step(n)` | 1ステップの間のコマンドを `n` までにする |
| `no_steps()` | ステップを使わず、毎手コマンドを選ばせる |

- 終盤や決着の後など、ランダムな遊び手では届きにくい局面は、その局面を作る関数を `from_start` に渡した `Fuzz` を足して網羅する。
- `commands_per_step(n)` は、`n` 個出した後、遊び手と生成関数に聞かずに1ステップ進める。その分の乱数も引かない。席ごとの上限は、遊び手の側で数える。
- `no_steps()` では `command_chance` を使わない。遊び手が `None` を返したら、そのシードを終える。`on_step` を持たないゲームに使う。

### シード探しと台本化

- `Fuzz::find(条件)` は、条件を満たす最初の実行を返す。各シードは1回だけ流し、不変条件は確かめる。
- `FuzzRun::scenario()` は、操作列を台本にする。コマンドは `@T コマンド`、残りのステップは `step N` になる。
- `from_start` で作った局面は、台本に書けない。開始のコマンドで局面を作るゲームは、`Fuzz::new()` と `Fixed::new([start]).then(遊び手)` で始める。

## 遊び手(`Policy`)

状態を見て次の操作を選ぶ。`Fuzz::policy` に渡す。

- `None` を返すと1ステップ進める。
- `FnMut(&mut Rng, &State) -> Command` は、そのまま遊び手になる。
- `Fixed::new([…])` は決まった手順を出す。`.then(遊び手)` で、その後を別の遊び手に任せる。
- 乱数は、渡された `Rng` だけから引く。
- `reset` は、シードごとに遊び手を最初に戻す。
- `observe(状態, イベント)` は、操作ごとのイベントを受け取る。`Fuzz` が呼び、既定は何もしない。
- 仕込みのコマンドの後は、`observe` の代わりに `observe_staged` が呼ばれる。既定は `observe` と同じである。

### 先読み(`Lookahead`)

状態の写しで、コマンド(`command`)とステップ(`step` / `steps` / `step_until`)を試す。

| 作り方 | 乱数の未来 |
|---|---|
| `Lookahead::new` | 見える(乱数ごと複製する) |
| `Lookahead::reseeded(state, seed)` | 見えない(`Reseed` で写しの乱数を入れ替える) |

- `seed` は、遊び手に渡された `Rng` から引く。
- 1手の候補どうしは、同じ `seed` で比べる。

`Reseed` の実装は[ルールの宣言](rules.md)の「乱数」。

### 役割ごとの遊び手(`RolePolicy` / `Seats`)

役割から見えるものだけで選ぶ遊び手を、席に並べて1つの `Policy` にする。ルール集合が `omochabox::Observe` を実装しているときに使える。

- `RolePolicy::choose(rng, role, view, seen)` は、役割から見た状態と、前に選んでから見えたイベントを受け取る。伏せた値は伏せたまま渡る。
- `FnMut(&mut Rng, &Role, &View) -> Option<Command>` も、そのまま使える。
- `Seats::new().seat(役割, 遊び手)…` で席に並べる。
- 対戦相手([`omochabox-bot`](bot.md) の `Bot`)は `.bot(役割, 対戦相手)` で席に着ける。画面と同じ相手を計測に使える。
- `Seats` が聞くのは、入力待ちで待っている役割(`awaiting_roles` の名前)だけである。名前がなければ全員に聞く。
- 聞く順は、乱数で決めた席からの順である。最初に返った手を使う。
- `Seats` は、仕込みのコマンドから出たイベントを席に渡さない。
- `Observe::may_issue` が偽のコマンドを選ぶと panic する。

## 網羅(`Coverage`)

複数のテストの結果を足し合わせ、使われなかったコマンドや出なかったイベントを見つける。網羅のテストは1本(`tests/coverage.rs`)にまとめる。

| 足すもの | 関数 |
|---|---|
| `Fuzz` の結果 | `add_runs` |
| 台本 | `run_scenario`(初期状態から実行し、コマンド・イベント・決着を数える) |
| 手書きのテストで起こしたイベント | `add_events` |

| 確かめること | 関数 |
|---|---|
| 仕込みを除く全コマンドが使われた | `assert_all_commands` |
| イベントの種類が出た | `assert_events(&["Moved", …])` |
| ラベルが出た | `assert_labels(&[…])` / `assert_labels_each(A::ALL, \|r\| …)` |
| 決着の結果が出た | `assert_results` |

- イベントの種類は、`Debug` 表記の先頭の名前(`testing::event_kind`)である。回数は `event_count` で読む。
- `#!from` を使う台本を流すときは、`Coverage::starts::<N>()` で開始局面を登録する。

### ラベル

`Ignored` の理由のように、イベントの中身で分けて数えるときに使う。

- `labeler(|e| …)` で、最初に1回だけ登録する。どの入口のイベントも、同じ関数で数える。
- 起きた直後の状態も見るときは、`labeler_in(|e, s| …)` を使う。同じ関数を `Fuzz::labeler_in` にも渡す。`Fuzz` の分は `FuzzRun::labels` に残り、`add_runs` が数える。
- `assert_labels_each` に渡す `ALL` は、`derive(Arg)` のものでも手書きでもよい。

## 手書きのテスト(`Driver`)

状態とイベントを持ち、操作を1つずつ進める。

| 関数 | 働き |
|---|---|
| `command` / `step` / `steps` | 進める。返り値はその操作で起きたイベント |
| `line` / `lines` | 台本の1行(`step` かコマンド)で進める |
| `step_until(条件, 上限)` | 条件を満たすまで進め、進めた数を返す |
| `script(source)` | 台本をまるごと流す |
| `check(op, before, after, events)` | 操作のたびに不変条件を確かめる。形は `Fuzz::check_op` と同じ |
| `state_mut` | 局面を作る。不変条件は確かめない |
| `last_diag()` | 最後のコマンドの診断値 |

- `script` では `@T` / `repeat` / `advance` / `step until` も使える。`show` と先頭の指定は無視する。
- 状態を受け渡しながらイベントを集めるテストには、`Outcome::collect_into` を使う([ルールの宣言](rules.md)の「`Outcome` の組み立て」)。

## 診断値

`Traced` を返すコマンドの診断値を受け取る。

- `Fuzz::check_diag(|d| …)` は、毎コマンド確かめる。崩れたら、`check` と同じく最小化した再現手順を添える。
- `FuzzRun::diags` は、実行ごとの値である。順は `commands` と同じである。`Traced` を返さないコマンドの値は `Diag::default()` になる。
- 手書きのテストでは、`Driver::last_diag` か `Rules::handle_traced(...).diag` を使う。

## 計測

遊び手の実行から数を集める。値の良し悪しは判断しない。

計測の値は、`FuzzRun` に残る記録(`options` / `ignored` / `labels` / `trace`)から数える。`check_op` などの関数から外の変数に数えると、決定論の確認の2回目でも数えて2倍になる。外の変数に数えるときは `determinism(false)` を付ける。

### 結果の集計(`Tally`)

実行を結果のラベルで数え、決着の整数の属性を名前ごとに集める。

| 関数 | 働き |
|---|---|
| `Tally::of(&runs)` | 結果のラベルで数える。決着しなければ `unfinished` |
| `of_by(&runs, \|r\| Tally::label_with(r, "stars"))` | 分類を変えて数える |
| `stats(name)` | 属性の最小・中央・最大・平均・合計 |
| `record(&status, by)` | 自前のループの、最後の進行の状態を1つ足す |
| `merge` | 並列に数えた結果をまとめる |
| `count` | イベントやコマンドの回数を足す |
| `value` / `values` / `histogram` | 値を足す / 足した値の列 / 値ごとの回数 |

`Display` で一覧を出す。平均の表示は小数2桁である。

### 選択の幅(`Choices`)

コマンドの使われ方と、選べる手の数を数える。

- `Fuzz::options(|s| 有効手の数)` は、コマンドを選ぶ前の状態で有効手の数を記録する。
- `Fuzz::ignored(|events| 無効か)` は、コマンドのイベントから、無効だったかを記録する。
- どちらも、順は `commands` と同じである。
- 何を有効手と数えるかは、利用者が決める。

`Choices::of(&runs)` は次を出す。

| 項目 | 中身 |
|---|---|
| コマンドごとの使用 | 使用回数・割合 `share`(千分率)・使った実行の数 |
| `ignored_rate` | 無効操作の割合 |
| `unused` | 使われなかったコマンド(仕込みを除く) |
| `options` | 有効手の数の分布(`Stats`) |
| `forced_rate` | 1手しかなかった割合 |
| `stuck` | 0手と数えた局面 |

### 2つの陣営の総当たり(`Matchup`)

`Matchup::play(&names, |行, 列| 対戦ごとの Side の列)` で、2つの陣営の遊び手を総当たりで戦わせる。同じ戦略どうしも含む。行は先の陣営である。

- 勝ち負けは `Side::of(&run, "red", "blue")` で求める。決着の順位の単独1位が勝ちである。同順位と未決着は引き分けになる。
- 勝率は千分率で、引き分けを半分の勝ちと数える。
- 3人以上のゲームは対象にしない。下の `Seating` を使う。

| 項目 | 中身 |
|---|---|
| `rate(行, 列)` | 行から見た勝率 |
| `rate_vs` | 先後を合わせた勝率 |
| `overall` | 全体の勝率 |
| `first_side_rate` / `mirror_rate` | 陣営の偏り |
| `dominated(許容)` | どの相手にも勝率が劣る戦略 |
| `cycles(余裕)` | 三すくみ |

`Display` は、表と、偏り・支配・三すくみを出す。このときの誤差の目安は 5% である。

### 3人以上の総当たり(`Seating`)

`Seating::play(&names, 席の数, 並び, |並び| 卓ごとの Placing の列)` で、席ごとに作戦を割り当てた卓を流し、順位を足す。`Placing` は、上位から並べた席の番号の組である。

| 並びの作り方 | 内容 |
|---|---|
| `Seating::every_lineup(作戦の数, 席の数)` | すべての並び |
| `Seating::against(作戦の数, 席の数, 基準)` | 基準の作戦の中に1人ずつ入れる |

| 項目 | 中身 |
|---|---|
| `win_rate` | 作戦ごとの1位率。同順位は分け合う |
| `mean_place_x100` | 作戦ごとの平均順位(100 倍) |
| `seat_rate` | 席ごとの1位率(席順の偏り) |
| `pairwise` | 同じ卓の2席を比べた `Matchup`。行は前の席の作戦 |

- 順位は `Seating::placing(&run, &["p1", …])` で、決着の順位から求める。
- 順位にない席は最後になる。未決着は全員同順位になる。
- 支配される作戦と三すくみは、`pairwise` で見る。

### 展開の推移(`Swing`)

途中の優勢度を記録し、逆転や接戦を数える。

- `Fuzz::trace(|s| vec![優勢度, …])` は、開始時とステップごとに、陣営・席ごとの優勢度を記録する。`no_steps` のときはコマンドごとに記録する。
- 何を優勢と見なすかは、利用者が決める。
- 差は、最大と2番目の差である。差が `close` 以下の間は接戦とし、首位を決めない。接戦の中の入れ替わりは、逆転と数えない。

`Swing::of(&run.trace, close)` は1回の実行を、`Tally::swings(&runs, close)` は全部の実行の分布を出す。

| `Swing` | `Tally::swings` の名前 | 中身 |
|---|---|---|
| `lead_changes` | `lead_changes` | 首位が替わった回数 |
| `last_change` / `last_change_percent()` | `last_change_pct` | 首位が最後に替わった時期 |
| `max_margin` | `max_margin` | 差の最大 |
| `close_percent()` | `close_pct` | 差が `close` 以下だった割合 |
| `comeback` | `comeback` | 最後の首位が最も負けていた差 |
| `margin_at(p)` | `margin_p25` / `margin_p50` / `margin_p75` / `margin_end` | 時点ごとの差 |

### 状態の到達数(`Reach`)

全部の実行で到達した、異なる状態の数を数える。

- `Fuzz::reach(|s| 表記)` は、開始時と操作のたびに、状態の表記のハッシュ(FNV-1a 64bit)を記録する。`FuzzRun::reached` に重複なしで残る。
- 同じ表記の状態は、同じ状態と数える。タイマーや乱数など、遊びに効かない差は表記から落とす。
- 小さなルールを総当たりで数えるときは、`Diagram::state_count` を使う。

`Reach::of(&runs)` は次を出す。

| 項目 | 中身 |
|---|---|
| `distinct` | 異なる状態の数 |
| `per_run` | 1回あたりの分布(`Stats`) |
| `growth` | 実行を足すごとの累計 |
| `new_rate(n)` | 最後の `n` 回で新しい状態を見つけた実行の割合(千分率)。頭打ちの目安 |

## 並列に流す(`testing::parallel`)

`testing::parallel(seeds, threads, |seeds| Fuzz::…seeds(seeds)…run())` で、シードを分けて別のスレッドで流す。

- シードを `threads` 個のまとまりに分ける。0 ならコアの数になる。
- 結果は、シードの順につなげて返す。1つのスレッドで流したときと同じ列になる。
- 渡すのは `Fuzz` ではなく、`Fuzz` を組み立てる関数である。`Fuzz` は遊び手や関数を借りて持てるためである。
- `command` の生成漏れの検査は、まとまりごとに行う。

## 決定論の予防

ルールのクレートに clippy の設定を置き、決定論を崩す書き方を検出する。

| 設定 | 禁止するもの |
|---|---|
| `clippy.toml` の `disallowed-types` | `HashMap` / `HashSet` |
| `clippy.toml` の `disallowed-methods` | `Instant::now` / `SystemTime::now` |
| `#![deny(clippy::float_arithmetic)]` | 浮動小数の演算 |

- フレームワークは浮動小数を禁止しない。同じ実行ファイルの中では再現できる。
- オンライン(`net`)で交換する値に、浮動小数は使えない。整数か固定小数点で持つ。
- `Wire` の実装があるのは、整数・bool・文字列・Option・Vec・組・BTreeMap・BTreeSet・配列である。
- 見本では、ルールのクレートに許可していない依存が入るとテストが落ちる。

## スナップショット

台本のログを `*.expected.txt` と比べる。

- 期待ログは、意図した変更のときだけ `BLESS=1` で書き直し、目で確かめる。

| 台本のディレクトリ | 結果 |
|---|---|
| ない | 失敗する |
| あるが、台本がまだない | 何もせずに通す |
| 台本がある | 台本ごとに比べる |

## 状態遷移図(`Diagram`)

初期状態から、与えたコマンドと1ステップを総当たりで適用し、到達できる状態と遷移を Mermaid の `stateDiagram-v2` で出す。

```rust
let text = Diagram::<Rules>::new()
    .start(Bomb::default())
    .commands([Command::Light { fuse: 1 }, Command::Light { fuse: 2 }])
    .label(|b| match (b.exploded, b.fuse) {
        (true, _) => "爆発した".to_string(),
        (false, Some(n)) => format!("燃えている(残り{n})"),
        (false, None) => "火がついていない".to_string(),
    })
    .mermaid();
```

- `label` が返す文字列が同じ状態は、同じ状態とみなす。既定は `Debug` である。カウンタなどの差を落とすと、状態の数を抑えられる。
- 状態が変わらない操作は描かない。`self_loops(true)` で描く。
- 1ステップは `ON_STEP` 全体を指し、1本の遷移 `step` になる。
- 状態の数の上限は `max_states` で変える。既定は 200 である。達したら探索を打ち切り、末尾に注記を入れる。

この例の全体は `examples/tips/minimal/tests/invariants.rs`、図は `examples/tips/minimal/bomb.mmd` にある。

### 詰みの判定(`reaching`)

`reaching(|s| 目標)` は、同じ探索で、各状態から目標を満たす状態へ届くかを求める。ゲーム側の詰みの判定が正しいかを、総当たりで確かめるときに使う。

| `Reaching` の項目 | 中身 |
|---|---|
| `can_reach(表記)` | その状態から目標に届くか |
| `doomed()` | 目標に届かない状態 |
| `states()` / `reaching_count()` | 全部の状態 / 届く状態の数 |
| `transitions()` | 遷移の列。前後で成り立つことを確かめる |
| `truncated` | 探索を打ち切ったか |
