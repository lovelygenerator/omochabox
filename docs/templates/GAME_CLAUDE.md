<!--
omochabox を使うゲームのリポジトリ用の AI 指示書の雛形。

使い方:
1. このファイルを、ゲームのリポジトリの直下に `CLAUDE.md`(Claude Code)または `AGENTS.md`(その他の AI)としてコピーする
   (両方に対応するなら同じ内容を2つ置くか、片方から他方へのリンクにする)
2. `<…>` の部分(ゲーム名・クレート名・ルール集合の名前)を自分のものに置き換える
3. 「このゲームについて」の節に、ゲームの概要と決まったことを書いていく(AI が作業の最初に読む)
4. 先頭の HTML コメント(この説明)は消す

`cargo omochabox new <名前>`(`cargo install omochabox-cli`)を使うと、この雛形(名前を当て、この説明を消したもの)と設計書の雛形 `GAME_SPEC.md` を、下の「構成」のワークスペースと一緒に作れる。

この雛形は omochabox を「使う」側の規約で、omochabox 自体の開発規約ではない。
-->

# <ゲーム名> 開発規約(AI向け)

このリポジトリは、フレームワーク **omochabox**(おもちゃ箱)でゲームのルールを書いている。
作業を始める前に、この文書と「このゲームについて」の節を読むこと。

この文書は omochabox のガイドの第5部(設計指針・命名・AI と作る流れ・落とし穴)の要約。考え方と書き方の詳しい説明は omochabox の `docs/guide/`、書式・規約の一覧は `docs/reference/`、写して使える小さな例は `examples/tips/`、5本の完成品は `examples/tutorial/` にある。

## このゲームについて

<!-- ゲームの概要、決まったこと(日付つき)、まだ決まっていないことをここに書く。AI が決めたことも、人が了承したら書き足す -->

- 概要: <1〜3行>
- 決まったこと:
- 未決:

## 進め方(これが基本の流れ)

人は**仕様を言葉で伝え、結果を確かめる**。AI はその間をすべて受け持つ。画面や入力より先に、ルールとテストとログを揃える。

1. **設計書を書く**: 頼まれたことを、5つの問い(状態は何か・誰がいつ操作するか・時間はどう進むか・誰に何が見えないか・どう終わるか)に答えて、状態・コマンド・ルール・イベント・決着・不変条件・台本の一覧に分ける(雛形は omochabox の `docs/templates/GAME_SPEC.md`)。曖昧なところは「本案」を添えて未決事項に書き、人に選んでもらう。決まったことは「このゲームについて」にも書く
2. **ルールを書く**: 状態(`struct`/`enum`)とイベントを作り、`#[omochabox::rules]` のモジュールにルールを書く
3. **不変条件を書く**: 「何があっても崩れてはいけないこと」を1つの関数 `check` にし、`Fuzz` に流す
4. **台本を書く**: 典型的な流れを `.scn` にし、CLI で動かしてログを**自分で読む**。仕様の穴(意図と違う動き)はここで見つける
5. **期待ログを固める**: ログが意図どおりだと確認してから、期待ログを作る
6. **報告する**: 何を作ったか、決めた仮定、ログで気づいたこと(穴・直したこと)を短く伝える。ログ全文を貼らず、要点と見るべき箇所だけを書く
7. 描画・入力・音は**ルールが固まってから**。足すときも、ルールのクレートには入れない

変更のたびに `cargo fmt && cargo clippy --all-targets && cargo test` が通ること。

## 構成

```text
Cargo.toml                workspace
rules/                    ルールのクレート。依存は omochabox だけ。描画・入力・音・時刻・乱数の外部クレートを入れない
sim/                      表示文言(Narrate)と CLI。依存は rules と omochabox-runtime
scenarios/<ルール集合>/    台本 *.scn と期待ログ *.expected.txt
view/ など                描画・入力(足すときだけ)。ルールを書かない
```

各クレートの `Cargo.toml`: ルールのクレートは `[dependencies] omochabox`、`[dev-dependencies] omochabox-runtime`。sim は `[lib]`(`ENTRIES` を公開)と `[[bin]] name = "sim"`(`src/main.rs`)の両方を持ち、`rules` と `omochabox`・`omochabox-runtime` に依存する。`lib.rs` が無いと `cargo build` が落ちる。

依存は一方向: `描画(view) → omochabox-runtime → omochabox ← ルール(rules)`。
ルールのクレートは omochabox-runtime に依存しない(テストでだけ `dev-dependencies` として使う)。

## ルールの書き方

ルールは**純粋関数**: 状態を値で受け取り、新しい状態と「何が起きたか」(イベント)を返す。

```rust
pub type Outcome = omochabox::Outcome<MyState, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 外から与える操作(コマンド)
    #[rule(command)]
    pub fn light(state: MyState, fuse: u32) -> Outcome { /* … */ }

    /// 毎ステップ order の昇順に適用される
    #[rule(on_step, order = 1)]
    pub fn burn(state: MyState) -> Outcome { /* … */ }
}
```

- ルールは inline の `mod` の中に書く(別ファイルのモジュールは読めない)
- `#[rule(command)] fn 名前(state: S, 引数: 型, ...) -> Outcome` — 第1引数は状態の値渡し。追加の引数も `名前: 型` の値渡しで、型は `FromStr` と `Display` が対で往復できること(台本・通信で読み書きするため)。`String` も使える
- 引数にする列挙(向き・難易度・種類など)は `#[derive(omochabox::Arg)]` を付ける。`FromStr`・`Display`・`Debug`(台本の名前。`derive(Debug)` は付けない)と、全部の値 `ALL`・名前 `arg_name()`(トレイト `omochabox::Arg`。使うときは `use omochabox::Arg;`)を生成する。名前は列挙子名の snake_case(`IceMage` → `ice_mage`)、変えるときは `#[arg(name = "…")]`、読むときだけの別名は `#[arg(alias = "…")]`。生成順の番号(`u3`・`m2`)は `#[derive(omochabox::Arg)] #[arg(prefix = "u")] pub struct UnitId(pub u32);`(`u3` と `3` を読み、`u3` で書く)。席のように内部を 0 始まりで持つなら `#[arg(prefix = "p", offset = 1, max = MAX_PLAYERS)]`。**手で `FromStr` / `Display` を書かない**
- 台本・テストの局面を作るためだけのコマンド(敵を置く・階を移るなど)は `#[rule(command, staging)]` にする。ふつうの遊びのコマンドと区別され、`Fuzz` の生成漏れの検査と `Coverage` の網羅の対象から外れ、`--commands` では別の見出しに出る。ログでも仕込みと分かるイベントにする
- `#[rule(on_step, order = N)] fn 名前(state: S) -> Outcome` — 引数は状態だけ。`order` は重複不可
- 参照・`self`・ジェネリクス・async は使えない(コンパイルエラー)
- 引数のないコマンドはユニットの列挙子(`Command::Toggle`)、引数ありは `Command::Light { fuse: 3 }`
- 遊び手(テストの `Policy`)がコマンドの受理を前もって知りたいとき(置けるか・買えるか)は、ルールの中の検査を `pub fn can_build(state, …) -> Result<(), 理由>` のような公開関数にし、ルールと遊び手が**同じ関数**を呼ぶ。遊び手の側に検査を写さない(ルールを変えたときにずれる)
- 局面に合わない操作(例: 配る前の `hit`)を黙って無視すると、ログに何も出ず、台本を読んでも気づけない。`Outcome::only_event(state, Event::Ignored { reason: Ignore::NotStarted })` のように「できなかった」ことを理由つきのイベントで返す。理由は `#[derive(omochabox::Arg)] pub enum Ignore { … }` にすると、網羅のテストで `Ignore::ALL` を使って全部の理由が出たかを確かめられる
- 戻り値は `Outcome::unchanged(state)`(何も起きない)か `Outcome::only_event(state, event)`(イベント1つ)など
- `#[rules]` が `Command`(enum。関数名を UpperCamelCase にしたもの)と `Rules`(`RuleSet` の実装。`Rules::handle`・`COMMANDS`・`ON_STEP`・`parse_command`・`format_command`・`step`・`parse_line`)を生成する。呼ぶ側は `use omochabox::RuleSet;`。**生成物は手で書き換えない**。ルールごとの分岐を外周に書かない
- イベントは「何が起きたか」だけ。表示の文言、効果音、演出の判断をルールに入れない
- 数値は `Hp` のようなnewtypeにする。プリミティブ(`u32`)のまま持ち回らない
- 個体どうしの相互作用(索敵・攻撃)は、状態全体を持つ集約のメソッドに置く。ステップ開始時点の状態で全員の判断を決めてから、まとめて適用する(同時解決)
- 見本: omochabox リポジトリの `examples/tips/minimal`(最小)、`examples/tutorial/`(1人・ティック制 / 2人・同時の入力と隠れ情報 / 3〜5人・順位 / シーンのある RPG / リアルタイムの2人対戦)、`examples/tips/`(やりたいこと別)

## 設計の指針

- **状態は1つの値**。導き出せる値は持たない(持つなら、作り直した値と一致することを不変条件にする)。変わらないデータ(地図・種類の定義)は状態の外の定数や表に置く。`Default` は「始める前」の正しい状態にする(`derive(Default)` が不変条件を破るなら手で書く)
- **コマンドは意図、結果はステップ**。複数の人が同時に操作するゲームでは、コマンドは意図(伏せた札・次の向き)だけを変え、結果はステップでまとめて決める。届いた順・席の番号で結果が変わらないようにする。「p1 を動かしてから p2 を決める」と書かない
- **ルールは不変条件が成り立つ単位で分ける**。`Fuzz` は既定でステップのルール1つごとに不変条件を確かめる。ルールの間の状態で崩れるなら同じルールにまとめるか、分けたまま `check_each_rule(false)` にしてコメントに理由を書く
- **シーンの分け方**: そのシーンだけの状態がなく全体の状態を直接変えるなら局面の列挙(`Phase::Town`)、全体の状態によらない計算なら関数に切り出す、始まり・進行・決着のある閉じた小さなゲームで単独で台本とテストを回したいなら別の `#[rules]` を入れ子にして委譲する。判断の基準は、共有する状態の多さ・単独でテストしたいか・コマンドの数
- **似たシーンは分けない**(通常戦とボス戦など)。値の違いは種類の定義の表、振る舞いの違いは1つの関数に置き、ルールの中に `if foe == Boss` を書かない
- **乱数の未来を状態に並べない**。次に何が出るか(山札の順・次の賞品)は、引くときに乱数で決める。並べると、先読みする遊び手から隠せない。シードから先が分かるゲームでは、シードを審判だけに見せる

## 決定論の規約(破らない)

同じコマンド列なら、必ず同じ状態・同じイベントになること。リプレイ、テスト、オンライン対応の前提。

- `HashMap` / `HashSet` を使わない → `BTreeMap` / `BTreeSet` / `Vec`
- 時刻(`Instant::now` / `SystemTime::now`)を使わない。経過は**ステップ数**で数える
- 乱数は**状態に持たせた `omochabox::Rng`**(xoshiro256++。`below`・`range`・`percent`・`pick`・`shuffle`)にする。外部の乱数クレートや OS の乱数は使わない。乱数の状態もルールの入力(状態の一部)として渡す。自作しない(生成する列は omochabox が版をまたいで変えないと約束している)
- 座標・数量は整数。浮動小数の演算はルールに入れない(機種をまたぐと結果が変わりうる)
- 連続した時間も「1ステップ = 1ティック」で表す(リアルタイムも同じ仕組み)
- 山札のシャッフルなどの乱数は、状態に `omochabox::Rng` を持たせて進める(`rng.shuffle(&mut deck)`。進めた後の `Rng` は状態に残る)。台本から動かすときの初期状態は `Default` なので、`Default` のシードを固定にする(`Rng::default()` はシード 0)。シードを変えて試したいときは、シードを設定するコマンド(`start <seed>` など)を足す。`Fuzz` では `from_start(|rng| State::new(rng.next_u64()))` でシードごとに変える。台本の題材に合うシード(会心が出る・クリアする)を探すときは `Fuzz::find`(見つかった実行を `scenario()` で台本にする)
- ルールのクレートに次を置いて、機械的に検出する:
  - `rules/clippy.toml`: omochabox の `examples/tips/clippy-determinism/clippy.toml` をそのままコピー(`HashMap`/`HashSet` と時刻の取得を禁止)
  - `rules/src/lib.rs` の先頭に `#![deny(clippy::float_arithmetic)]`
- `Fuzz` は各シードを2回流して結果の一致を確かめる。落ちたら、まず上の規約違反を疑う
- コマンド名・イベント名は集計(勝率など)で数えるので、安定した識別子として扱い、むやみに改名しない。予約語(`move` など)は関数を `r#move` と書くか `#[rule(command, name = "move")]` で台本上の名前にする。`step` / `turn` / `show` / `advance` / `repeat` / `def` / `call` は台本の組み込みの語なのでコマンド名にできない(引数のない `end` も台本の終端なので避ける)。`save` / `load` などは使ってよい
- 入力待ち・決着があるゲームは、`#[rules]` のモジュールに `#[rule(status)] pub fn status(state: &S) -> omochabox::Status` を書き(`Status::Running` / `awaiting()` / `awaiting_from(["p2"])` / `finished("clear").attr("stars", 2)` など。`result` は短い種類だけ、数値は `attr`、順位は `ranked`)。CLI の登録は `Entry::new` のままでよい。台本の `advance` で入力待ちか決着まで進められ、決着の後の `step` は何もしなくなる。`Fuzz` には `stop_on_finished()`。ルールを細かく分けて `on_step` の途中の状態では不変条件が成り立たないときは `Fuzz::check_each_rule(false)`
- 決まった局面(防衛の局面・選択中でないときなど)でだけ `on_step` を動かすゲームは、各ルールの先頭に同じ `if` を書かず、`#[rule(step_when)] pub fn step_when(state: &S) -> bool` を1つ書く。偽の間は `on_step` が何もしない。局面によらず動かすルールだけ `#[rule(on_step, order = N, always)]`
- 途中の局面(後半・ボスの前など)から台本を始めたいときは、表示の型に `omochabox_runtime::Starts` を実装し(`STARTS` と `start(name) -> Option<State>`。局面はゲーム側の関数で作る)、`Entry::new::<表示>("名前").starts::<表示>()` で登録して、台本の先頭に `#!from 名前` と書く。網羅のテストでは `Coverage::new().starts::<表示>()`
- 1コマンドで時間が進むゲーム(ローグライク・RPG のように `on_step` を使わない行動駆動のゲーム)は、`#[rule(clock)] pub fn clock(state: &S) -> Option<u64>` でゲームの時刻(ターン数など)を返す。台本のログの見出しがそれになる(返さないと外周のステップ数 0 のまま)。`Narrate::STEP` は時刻の呼び名(「ターン」)にする。`Fuzz` には `no_steps()`(毎手コマンドを選び、遊び手が `None` を返したら終わる)
- 複数のプレイヤーが同じステップに入力するゲーム(対戦格闘・同時手番)は、**コマンドは状態(押している入力・予約した行動)に書くだけにし、解決は `on_step` でまとめて行う**。こうすると同じステップのコマンドの適用順が結果に影響せず(`sync::CommandQueue` の並び順に頼らない)、遅れて届いた入力の巻き戻しでも「届くまでは前の入力のまま」が自然な予測になる。押し続ける入力はイベントではなく状態として持つ

## 台本(シナリオ)

1行1操作のテキスト。`#` 以降はコメント。

```text
light 3      # コマンド名と引数を空白で区切る
step 2       # 2ステップ進める(省略時は1)。turn も同じ
show         # 現在の状態を表示
@40 light 5  # 先に40ステップ目まで進めてから行う
@+5 light 1  # 先に今から5ステップ進めてから行う(相対)
repeat 3     # 間の行を3回繰り返す(ブロックの入れ子なし)
@+10 light 1
end
repeat 100 step   # 1行の操作を100回(def の中にも書ける)
def 束       # 行の束に名前を付け、call 束 で呼ぶ(引数なし)
light 2
end
step until finished max 500  # 決着まで進める(max 必須。#[rule(status)] が要る)
step until awaiting max 500  # 入力待ちか決着まで進める(max 必須。#[rule(status)] が要る)
step until clock 300 max 900 # ゲームの時刻 300・入力待ち・決着のどれかまで(#[rule(clock)] も要る)
```

- これらは読むときに平らなコマンド列へ展開される(`--expand` で確認できる)。ゲーム側の状態は読まない
- 整形ログでは、繰り返した行に何回目か(`line 5, 3/100`)が付き、同じ中身が続く区間は `… same line, K times (…)` に折りたたまれる。jsonl は折りたたまない

- 空白などを含む引数は `"…"` で囲む(`\"` と `\\` でエスケープ)
- 個体は生成順の id で指す(`m1`、`u3` など。数字だけでもよい)
- 台本は `scenarios/<ルール集合>/` に置く。**ひとつの台本にひとつの狙い**(例: 通常の流れ、境界、失敗する操作)を書き、先頭にコメントで狙いを書く
- 動かす: `cargo run -p <sim のクレート名> -- <ルール集合> scenarios/<ルール集合>/<名前>.scn`
  - `--format jsonl` で機械的に読める出力(`type`: command / step / event / state)
  - `-- <ルール集合> --commands` でコマンド一覧(`--format jsonl` で引数の型つきの JSON)

## テスト

| 種類 | 置き場所 | 書くこと |
|---|---|---|
| 単体テスト | `rules/tests/` または `#[cfg(test)]` | ルール1つずつ。テスト名は**日本語の仕様文**(例: `燃えている間は火をつけ直せない`) |
| 不変条件 | `rules/tests/invariants.rs` | `Fuzz` で固定シードのランダムな操作列を流し、操作のたびに `check` を確かめる |
| 全状態の総当たり | `rules/tests/` | 状態空間が小さいルールだけ。全状態 × 全コマンドで `check` を確かめる |
| スナップショット | `sim/tests/scenarios.rs` | 台本のログと `*.expected.txt` を比べる |

### 不変条件(Fuzz)

```rust
use omochabox_runtime::testing::Fuzz;

fn check(before: &MyState, after: &MyState, events: &[Event]) -> Result<(), String> {
    // 崩れてはいけないことを書く。崩れたら理由(日本語)を Err で返す
    Ok(())
}

#[test]
fn ランダムな操作列でも不変条件が守られる() {
    Fuzz::<rules::Rules>::new()
        .seeds(1..=200)
        .steps(50)
        .command(|rng, state| /* rng と state だけから Command を作る */)
        .check(check)
        .run();
}
```

- `check` は**仕様そのもの**。「状態とイベントが食い違わない」「あり得ない値にならない」「終わった後は変わらない」を書く。ルールの実装を写しただけの `check` は意味がない
- `.command(...)` の生成関数は、渡された `rng` と `state` だけから作る(外の乱数・時刻を使うと決定論の確認で落ちる)
- **コマンドを足したら、生成関数にも足す**。足し忘れると `commands that were never generated by the random sequences` と失敗する(仕込みのコマンドは対象外)
- 画面に出す対戦相手は `src/bot.rs` に書く。`omochabox-bot` の `Bot` を `Npc<性格>` に1回実装し、強さ(`Skill`)と性格(点数の重み)の一覧 `ROSTER` を置く。2人・完全情報のゲームは `Position`(合法手・手を当てた局面・点数)を実装すれば先読みは手で書かない。画面は `ask`、テストは `Seats::new().bot(役割, 対戦相手)` で同じ相手を呼ぶ。`testing::Policy` は画面から使わない
- 遊び手(`Fuzz::policy`)は一部のコマンドしか使わないので、生成漏れを検査しない。ランダムな操作列(`command`)を途中の局面(`from_start`)から流すときは、その局面から出せないコマンドだけを `uncovered(["start"])` で外し、`policy` に逃げない。直前の操作で不変条件を変える(入力待ちのステップは何も変えない など)ときは `check_op(|op, before, after, events| …)`。全コマンドが使われたかは `testing::Coverage` で確かめる。**網羅のテストは `tests/coverage.rs` の1本にまとめる**: `Coverage::new().labeler(|e| …)` でラベルの付け方を1回だけ登録し、`add_runs`(複数の `Fuzz`)・`run_scenario`(全部の台本)・`add_events`(手書きの局面のイベント。局面は `tests/common` の関数にしてほかのテストからも使う)を足し合わせてから、`assert_all_commands()`・`assert_labels_each(Ignore::ALL, |r| format!("{r:?}"))`(理由の全部。一部なら `assert_labels(&[…])`)・`assert_results(&["clear", "defeat"])` を確かめる。ログの文字列を検索して確かめない
- 遊び手の操作列を台本にするときは `FuzzRun::scenario()`(`@T コマンド` の行になる)。開始のコマンドで局面を作るなら `Fuzz::new().policy(Fixed::new([start]).then(遊び手))`。手で長い台本を書かない。書き出した台本は先頭に `#!format brief` を書く(イベントを出さなかった操作の行を省くので期待ログが短くなる)
- 失敗したら、出力のシード・手数・操作・直前の状態・履歴から再現する。`check` を緩めて通さない。ルールのバグか、`check` の誤りかを判断して直す
- `Fuzz::<R>::from_start(|rng| 初期状態)` で、シードごとに違う初期状態から始められる(状態に `Default` がないとき)
- `Fuzz` は生成したコマンドが台本の1行(`format_command` → `parse_line`)で元に戻るかを自動で確かめる。境界の値(負の座標・空白を含む文字列)は `testing::assert_round_trip::<Rules>(command)` で手で確かめる。往復のテストを自分で書かない
- 手書きのテストでコマンドとステップを1つずつ当てるときは `testing::Driver::<Rules>::new(state)`(`command` / `step` / `steps` がその操作のイベントを返す)。`.check(|op, before, after, events| …)` で操作のたびに不変条件を確かめる。台本の行で書きたいときは `d.lines(["move n", "step"])`。状態を受け渡す形で書くなら `s = Rules::step(s).collect_into(&mut events)`。進め役・出来事を集める関数を自作しない
- ティック制で遊び手が毎ティック操作して人の手の速さを超えるときは `Fuzz::commands_per_step(n)` で1ステップの手数を抑える
- 先読みする遊び手(状態を複製して手を試す)は `testing::Lookahead::reseeded` を使い、ルール集合の型に `omochabox::Reseed` を実装する。`Lookahead::new` は乱数ごと複製するので、未来の乱数が見えてしまう。1手の候補は同じシードで比べる
- 遊び手の結果の分布(勝率・得点など)は `testing::Tally::of(&runs)` で数え、`println!("{tally}")` で出す(`of_by(&runs, |r| Tally::label_with(r, "stars"))` で分類を変える)。自前の遊び手のループなら最後の状態の `Rules::status(&s)` を `tally.record(&status, None)` で足す。出来事の回数も `Tally::count` で数える。数え上げを `BTreeMap` で手で書かない。良し悪しの判断はしない

### スナップショット

`sim/tests/scenarios.rs` が `scenarios/<ルール集合>/*.scn` を実行して `*.expected.txt` と比べる(雛形は下の「sim の作り方」)。

- ログの枠(`line 3`・`■ finished`)と誤りの文は英語で出る。`OMOCHABOX_LANG=ja` を付けると日本語になる。期待ログはいつも英語の枠で比べる
- 期待ログを作る・更新するのは、**CLI の出力を自分で読んで意図どおりだと確認した後だけ**: `BLESS=1 cargo test -p <sim のクレート名> --test scenarios`
- 差分が出たら、ルールを変えたことで**ログがどう変わったか**を読んで、意図した変化か確かめてから更新する。通すためだけに更新しない
- 見る人・形式・省き方は**台本の先頭に書く**: `#!as p2`(その役割から見たログ)・`#!format brief`・`#!quiet`(細かい出来事を省く)。テストは `Entry::run` で流すので、ファイル名で見る人を切り替えない。CLI も `--as` / `--format` を付けなければ先頭の指定に従う(`--referee` で審判から見る)
- 長い台本の期待ログが読めない長さになるときは、ログの文字列を間引かない。表示の型に `fn minor(event, state) -> bool`(毎ステップ起きて筋に関わらない出来事なら真)を書き、台本の先頭に `#!quiet` を書く

## sim の作り方(表示文言と CLI)

表示文言はルールの外(`sim/`)に書く。ルールが固まる前は `DebugText` で十分。

```rust
// sim/src/lib.rs
use omochabox_runtime::{cli::Entry, DebugText, Narrate};

pub struct MyText;

impl Narrate for MyText {
    type Rules = my_rules::rules::Rules;
    const STEP: &'static str = "t";                 // ログの見出し(t = ティック、turn など)
    fn event(event: &my_rules::Event) -> String { /* 日本語の文言 */ }
    fn state(state: &my_rules::MyState) -> Vec<String> { vec![format!("{state:?}")] }
}

pub const ENTRIES: &[Entry] = &[Entry::new::<MyText>("<ルール集合>")];
// 文言を書く前: Entry::new::<DebugText<my_rules::rules::Rules>>("<ルール集合>")
```

```rust
// sim/src/main.rs
fn main() -> std::process::ExitCode {
    omochabox_runtime::cli::main(<sim のクレート名>::ENTRIES)
}
```

- `Narrate` は表示側の型に実装し、`type Rules` で対象を指す(ルール集合の型には直接実装できない)
- 新しいイベントを足したら、`event` の `match` に文言を足す(足し忘れはコンパイルエラー)
- 隠れ情報があるゲーム(手札・伏せ札・盗んだ札・未識別の道具)は、ルール集合の型に `omochabox::Visibility` を実装する。役割(`Role`。観戦者・各席。`#[derive(omochabox::Arg)] pub enum Role { Spectator, Seat(Seat) }` と書けば `spectator` / `p1` で読み書きできる。`Display` / `FromStr` を手で書かない)と、イベントごとの見え方 `event_scope`(`Scope::All` / `Only(役割)` / `Redacted { full, others }`)を書く。伏せる値はイベントの型で表す(`card: Option<Resource>` にして、ルールは `Some`、伏せた形は `None`)。無効な操作(`Ignored`)は出した本人だけ(`Only`)、シードのような値は審判だけにする。仕込みのコマンドの行は既定で審判だけに見える。役割に審判は入れない。見え方の関数は `view(state, Option<Role>) -> View`(`None` が審判)の1つにし、審判を含む見る人の型(`Viewer` など)を別に作らない(`report::run_as` の `role: Option<&Role>` と同じ形)。遊び手は自分の席の見え方 `view(state, Some(Role::Seat(me)))` だけを見る(状態全体を受け取るので、相手の伏せた札も読めてしまう。読まないのは遊び手の側の約束)。表示の型は1つにし、`NarrateAs::state_as(state, role)` で役割から見た `show` を書き(`view(state, Some(*role))`。審判の `show` は `Narrate::state` で `view(state, None)`)、`Entry::with_roles::<表示>("名前")` で登録する(CLI は `--as p2`、台本なら先頭に `#!as p2`)。伏せるかはイベントの種類で決め、値の中身で決めない
- 文言に状態の文脈(今の面・今の場所の名前など)が要るときは、イベントにその値を足さず、`fn event_in(event, state) -> String` を上書きして状態から読む(`state` はイベントが起きた直後の状態)

```rust
// sim/tests/scenarios.rs(そのまま使える。<sim のクレート名> を置き換える)
use omochabox_runtime::testing::assert_snapshots;

#[test]
fn すべてのシナリオのログが期待どおり() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scenarios");
    for entry in <sim のクレート名>::ENTRIES {
        // 台本と同じ名前の *.expected.txt と比べる。BLESS=1 なら書き出す。
        // 見る人・形式は台本の先頭の #!as / #!format に従う(Entry::run)
        assert_snapshots(root.join(entry.name), |path, source| {
            entry.run(source)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        });
    }
}
```

## 新しいルール・コマンドを足す手順(この順を守る)

1. 「このゲームについて」の節と、足すルールの意図を短く書く(用語は用語集に足す)
2. `#[rules]` のモジュールに、純粋関数としてルールを足す。単体テストを日本語の仕様文で書く
3. 不変条件: `check` が変わるなら先に更新する。コマンドなら `Fuzz` の生成関数にも足す
4. 新しいイベントなら `Narrate::event` に文言を足す
5. 台本を足す(または既存を直す)。CLI で動かし、**ログを読んで**意図どおりか確かめる
6. 意図どおりなら期待ログを更新する(`BLESS=1`)。差分を読んでからコミットする
7. `cargo fmt && cargo clippy --all-targets && cargo test`

## 大きな状態・ターン制と実時間

- ターン制: 1ステップ = 1ターン。`step` で進める
- 実時間: 1ステップ = 1ティック(固定の刻み)。描画側が一定間隔で `step` を呼ぶ。描画の補間は描画側の責任で、ルールには入れない
- 多数の個体: 近くの相手を探すとき全員を総当たりにすると遅い。必要になったら、ステップごとに作る一時の格子などで速くする(結果が総当たりと同じになることをテストで確かめる)。状態に索引を持たせない

## 描画・入力・音を足すとき

- ルールのクレートには入れない。`view/` など別のクレートに置く
- 固定の刻みで `Runtime`(`ValueRuntime`)の `step` を呼び、返るイベントを購読して演出する。入力はコマンドに変えて `Runtime::command` に渡す
- 状態の正本は `Runtime` が持つ。描画側や ECS 側から状態を直接書き換えない(変更はコマンドだけ)
- 見本: omochabox の `examples/tutorial/*/view`(Macroquad。各回の画面)

## 終わったら確かめること

人に報告する前に、次を自分で確かめる(人も同じ順で読む)。

1. 設計書の不変条件が、すべて `check` に入っているか(ルールを写しただけになっていないか)
2. 台本のログを読み、設計書の一覧と出来事が合っているか
3. 隠れ情報があるなら、各役割のログ(`--as`)に見えてはいけない値が出ていないか
4. 決着の種類(`assert_results`)・無視の理由(`assert_labels_each`)が全部出ているか
5. `cargo fmt && cargo clippy --all-targets && cargo test` が通るか

報告には、決めた仮定・未決事項・遊び手の計測結果(あれば)を書く。

## やらないこと

- ルールの中で描画・入力・音・ファイル・時刻・外部の乱数を扱う
- 外周(台本の実行・CLI・テスト補助)をゲームごとに手書きする(omochabox が持っている)
- `check` を緩めて・期待ログを更新してテストを通す(原因を直す)
- ゲームデザインの良し悪しを、頼まれていないのに議論する(仕様は人が決める。迷ったら仮定を書いて進め、報告で確認する)

## 用語

| 用語 | 意味 |
|---|---|
| ルール集合 | 1つの状態に対するルールの集まり。`#[rules]` を付けたモジュール |
| 状態(集約) | ルール集合が扱う状態全体を表す1つの値 |
| コマンド | 外から与える操作。`#[rule(command)]` の関数から生成される |
| ステップのルール | 毎ステップ order 順に適用されるルール。`#[rule(on_step, order = N)]` |
| ステップ | 時間の最小単位。ターン制なら1ターン、実時間なら1ティック |
| イベント | ルールが返す「何が起きたか」。表示や効果音の判断は含まない |
| ランタイム | ルールを実行し状態を保存するもの(`Runtime`)。標準は `ValueRuntime` |
| 台本 | コマンドとステップ進行を並べたテキスト(`.scn`) |
| 不変条件 | 何があっても崩れてはいけないこと。`check` に書く |

<!-- ここから下に、このゲームの用語を足していく -->
