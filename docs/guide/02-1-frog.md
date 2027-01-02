# 第1回 かえるの川わたり(1人・ティック制)

[目次](README.md) / [2. チュートリアル](02-tutorial.md) / 次: [第2回](02-2-duel.md)

走る車と流れる丸太を避けて川を渡り、向こう岸の4つの巣を全部うめるゲームです。完成品は `examples/tutorial/01-frog/`。

```sh
cargo run -p tutorial-frog -- frog examples/tutorial/01-frog/scenarios/road.scn   # 台本を流してログを読む
cargo run -p tutorial-frog-view                                                    # 画面で遊ぶ(矢印キー)
cargo test -p tutorial-frog
```

この回で覚えること:

- 状態を1つの値にする
- コマンドとステップのルールで時間を進める
- 乱数はシードを状態に持たせる
- 決着(結果のラベルと属性)を外周に伝える
- 遊び手に遊ばせて結果を数える
- ルールを1行も変えずに、画面で同じ台本を再生する

## 5つの問い

| 問い | 答え |
|---|---|
| 状態は何か | 盤(車と丸太の列のずれ)・かえるの位置・残機・時間・巣・とんぼ・得点・乱数 |
| 誰がいつ操作するか | 1人が、いつでも1マス跳ぶ |
| 時間はどう進むか | ティック制。車と丸太は列ごとの間隔で1マスずつ動く |
| 誰に何が見えないか | なし |
| どう終わるか | 巣を全部うめたら `clear`、残機がなくなったら `gameover`。属性に得点など |

## 状態を1つの値にする

ゲームの全部を1つの構造体に持ちます。車や丸太を1台ずつの実体にはせず、**列ごとの模様と、そのずれ**だけを持ちます。模様は変わらないデータなので、状態の外(`frog/data.rs` の表)に置きます。

```rust
pub struct Crossing {
    pub phase: Phase,           // Ready / Playing / Finished
    pub tick: u32,
    pub offsets: [u8; 8],       // 列ごとのずれ(0〜12)
    pub frog: Pos,
    pub best_y: u8,             // この命で一番進んだ行(得点用)
    pub lives: u8,
    pub time_left: u16,
    pub nests: [bool; 4],
    pub dragonfly: Option<Fly>,
    pub score: u32,
    pub last_cause: Option<Cause>,
    pub rng: Rng,               // omochabox::Rng。シードから作る
}
```

「どのマスに車があるか」は、状態から計算します(`Crossing::occupied`)。導き出せるものは状態に持たない、が基本です。持つものが少ないほど、食い違いが起きません。

`Default` は「`start` を待つ局面」です。台本はいつも `Default` の状態から始まるので、乱数のシードは `start` コマンドの引数で渡します。

## コマンドとステップのルール

外から与える操作は `#[rule(command)]`、時間とともに起きることは `#[rule(on_step, order = N)]` に書きます。

```rust
#[omochabox::rules]
pub mod rules {
    use super::*;

    /// R-010 跳ぶ
    #[rule(command)]
    pub fn hop(mut state: Crossing, dir: Dir) -> Outcome {
        if let Some(reason) = state.not_playing() {
            return ignored(state, reason);
        }
        let Some(to) = state.target(dir) else {
            return ignored(state, Ignore::Edge);
        };
        state.frog = to;
        let mut events = vec![Event::Hopped { to }];
        // …得点…
        state.land(&mut events); // 着地の判定(車・水・巣)
        Outcome { state, events }
    }

    /// R-020・R-021・R-030 列が動き、川の上のかえるが流され、着地を判定する
    #[rule(on_step, order = 10)]
    pub fn flow(mut state: Crossing) -> Outcome { /* … */ }

    /// R-035 時間が減る
    #[rule(on_step, order = 40)]
    pub fn clock(mut state: Crossing) -> Outcome { /* … */ }

    /// 遊んでいる間だけ時間が進む
    #[rule(step_when)]
    pub fn step_when(state: &Crossing) -> bool {
        state.playing()
    }
}
```

- 1ステップ = 1ティック。ステップのたびに `order` の小さい順にルールが当たります
- `step_when` が偽の間(始める前・決着の後)は、ステップのルールは何もしません。各ルールに同じ `if` を書かずに済みます
- 跳べない操作(始める前・盤の外)は、黙って捨てずに `Ignored { reason }` のイベントで返します。ログに理由が残り、テストで「全部の理由が一度は出たか」を確かめられます

`Dir` は台本の表記(`up` / `down` / `left` / `right`、別名 `u` など)を持つ列挙です。`#[derive(omochabox::Arg)]` を付けると、読み書きが生成されます。

```rust
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Dir {
    #[arg(alias = "u")]
    Up,
    // …
}
```

## 台本でログを読む

台本は1行1操作です。`step N` で N ティック進め、`show` で状態を出します。

```
# 道路: 車の来るマスへ跳ぶと死に、手前の岸から次の命(R-010・R-030・R-040)
start 1
show
hop up
# (6,2) には車がいる
hop up
show
```

```
[t   0] > start 1  (line 2)
         ・開始: シード 1
[t   0] > show  (line 3)
         → 遊んでいる t0 点0 残機3 時間200 かえる(6,0)
         →  10| O  O   O  O |
         →   9|==~~===~~~~~=|
         …
         →   2|...#..#....#.|
         →   1|..##....##...|
         →   0|......F......|
[t   0] > hop up  (line 4)
         ・跳んだ → (6,1)
[t   0] > hop up  (line 6)
         ・跳んだ → (6,2)
         ・死んだ: 車にひかれた((6,2))
         ・手前の岸から(残機 2)
```

画面がなくても、どのティックに何が起きたかが読めます。この回では、ログとテストで次の仕様の穴が見つかりました。

- **着地の判定をどこに置くか**: 初めは「列が動く」(order 10)と「着地の判定」(order 30)を別のルールにする予定でした。すると、列が動いた直後に、かえるが車と重なった状態ができます。`Fuzz` はルール1つごとに不変条件を確かめるので、「車と重ならない」が崩れます。そこで、着地の判定を order 10 のルールの最後に入れました
- **`Default` の状態**: `#[derive(Default)]` のままだと残機 0・時間 0 の状態ができ、不変条件に引っかかりました。`Default` を手で書きました
- **速すぎる遊び手**: コマンドはステップを挟まずに何度でも入るので、遊び手が1ティックで巣まで駆け上がりました。人の手の速さに近づけるため、`Fuzz::commands_per_step(1)` で1ティックに1手までにしました

## 文言を付ける

ログの文言は、ルールのファイルではなく `narration.rs` に書きます(`Narrate` の実装)。イベントの `match` に `_` を使わないので、イベントを足すとここがコンパイルエラーになり、文言の書き忘れに気づけます。

```rust
impl Narrate for FrogText {
    type Rules = frog::rules::Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Hopped { to } => format!("跳んだ → {}", pos(*to)),
            Event::Died { cause: c, at } => format!("死んだ: {}({})", cause(*c), pos(*at)),
            // …
        }
    }

    /// `#!quiet` の台本で省く細かい出来事(丸太ごと流された)
    fn minor(event: &Event, _: &Crossing) -> bool {
        matches!(event, Event::Carried { .. })
    }

    fn state(s: &Crossing) -> Vec<String> { /* show の文言と盤の絵 */ }
}

pub const ENTRIES: &[Entry] = &[Entry::new::<FrogText>("frog")];
```

`main.rs` は `cli::main(ENTRIES)` の1行です。

## 不変条件と期待ログ

不変条件(いつも成り立つこと)は `check.rs` に関数で書き、`Fuzz` でランダムな操作を流して確かめます。

```rust
let runs = Fuzz::<Rules>::new()
    .seeds(1..=40)
    .steps(1500)
    .command_chance(1, 3)
    .policy(Fixed::new([Command::Start { seed: 7 }]).then(random))
    .check_op(check_op) // 操作ごとに不変条件を確かめる
    .run();
```

- `Fixed::new([start]).then(random)` は「最初に `start`、後はランダム」です
- `check_op` には直前の操作(コマンドかステップか)も渡るので、「始める前のステップは何も変えない」のような条件も書けます
- `Fuzz` は各シードを2回流して結果が一致するか(決定論)、生成したコマンドが台本の1行と往復できるかも確かめます

台本のログは `scenarios/*.expected.txt` に固め、`cargo test` で比べます。ルールを意図して変えたときは、出力を目で確かめてから `BLESS=1 cargo test -p tutorial-frog --test scenarios` で書き直します。

## 決着と計測

決着は `#[rule(status)]` で外周に伝えます。結果のラベルは短い種類(`clear` / `gameover`)だけにし、数値は属性に添えます。ラベルに数値を詰めると、数えるときに文字列を解析することになるからです。

```rust
#[rule(status)]
pub fn status(state: &Crossing) -> omochabox::Status {
    match state.phase {
        Phase::Ready => omochabox::Status::awaiting(),
        Phase::Playing => omochabox::Status::Running,
        Phase::Finished(End::Clear) => omochabox::Status::finished("clear")
            .attr("score", i64::from(state.score))
            .attr("lives", i64::from(state.lives))
            .attr("ticks", i64::from(state.tick)),
        Phase::Finished(End::GameOver) => omochabox::Status::finished("gameover")
            .attr("score", i64::from(state.score))
            .attr("nests", i64::from(state.filled()))
            .attr("cause", /* 最後の死因 */),
    }
}
```

遊び手(`tests/common` の `Cautious`)は、跳ぶ4方向と待つを数ティック先まで試し、死なない候補を選びます。先読みには `Lookahead::reseeded` を使い、とんぼの現れる巣(乱数の未来)は見えないようにしています。100 シード流して数えます。

```rust
let runs = Fuzz::<Rules>::new()
    .seeds(0..100)
    .steps(10_000)
    .stop_on_finished()
    .commands_per_step(1)
    .policy(Cautious::new().look(3))
    .run();
println!("{}", Tally::of_by(&runs, |r| Tally::label_with(r, "lives")));
```

結果はクリア 23・ゲームオーバー 77 でした。クリアも失敗もするので、数値はそのままにしました。良し悪しを判断するのは作る人で、omochabox は数えるところまでです。

遊び手の1回の操作列は `FuzzRun::scenario` で台本にでき、`clear.scn` はそうして作りました。`#!format brief`(何も起きなかった操作の行を省く)と `#!quiet`(細かい出来事を省く)で、長い対局の期待ログを短くしています。

## ルールを変えずに画面を付ける

画面は別のクレート `view/`(`tutorial-frog-view`)にあります。ルールのクレートは1行も変えていません。画面がすることは3つだけです。

- 一定の間隔(10Hz)でランタイムを1ステップ進める(`sim.step()`)
- キー入力をコマンドに変えて渡す(`sim.command(Command::Hop { dir })`)
- 状態とイベントを読んで描く。死んだときの輪などの演出は `Died` のイベントから作る

台本を渡せば、同じ台本を画面で再生します。

```sh
cargo run -p tutorial-frog-view -- examples/tutorial/01-frog/scenarios/clear.scn
```

1ティックの実時間・跳びの補間・演出は、すべて画面の側で決めます。ルールは時間の長さを知りません。

## まとめ

- 状態は1つの値。導き出せるものは持たない
- コマンドは外からの操作、ステップのルールは時間とともに起きること。`step_when` で時間を止める
- 受け付けない操作は `Ignored` で返す
- 不変条件が成り立つ単位でルールを分ける
- 決着は短いラベルと属性。計測は遊び手と `Tally`
- 画面はルールの外。同じ台本を CLI でも画面でも流せる

## 次へ

[第2回](02-2-duel.md)では、2人が同時に、相手に見えない手を出すゲームを作ります。
