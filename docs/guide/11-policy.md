# 11. 遊び手と計測

[目次](README.md) / 前: [10. テストを組み立てる](10-test.md) / 次: [12. 表示とランタイム](12-runtime.md)

数値が適切かどうかは、何度も遊ばないと分かりません。この章では、プログラムの遊び手に遊ばせ、その結果を数える方法を説明します。

## 11.1 遊び手

遊び手(`testing::Policy`)は、状態を見て次のコマンドを選ぶプログラムです。`None` を返すと1ステップ進みます。`Fuzz::policy` に渡すと、シードごとに遊ばせられます。

```rust
impl Policy<Rules> for Pair {
    fn choose(&mut self, rng: &mut Rng, s: &Duel) -> Option<Command> {
        match s.phase {
            Phase::Ready => Some(Command::Start { seed: rng.below(1000) }),
            Phase::Finished => None,
            Phase::Bidding => {
                let waiting = s.waiting();
                if waiting.is_empty() {
                    return None; // 2人とも出した。ステップで開く
                }
                let seat = rng.pick(&waiting);
                let v = view(s, Some(Role::Seat(seat))); // 自分の見え方だけ
                Some(Command::Play { seat, card: self.0[seat.index()].choose(rng, &v, seat) })
            }
        }
    }
}
```

- 乱数は渡された `Rng` だけから引きます(`Fuzz` の二度流しが一致するように)
- 状態を持つ遊び手は `reset` でシードごとに最初へ戻します
- `FnMut(&mut Rng, &State) -> Command` の関数は、そのまま遊び手として使えます(ランダムな操作)
- 決まった手順の後を遊び手に任せるときは `Fixed::new([start]).then(遊び手)` です
- 隠れ情報のあるゲームでは、自分の見え方(`view`)だけから選びます。ルール集合に `Observe` を実装すれば、席ごとの遊び手(`RolePolicy`)を `Seats` に並べて、見え方と見えたイベントだけを渡せます([6.6](06-visibility.md#66-遊び手は自分の見え方だけを読む))
- 直前のイベントを見て選ぶ遊び手は、`Policy::observe(状態, イベント)` で覚えておきます(`Fuzz` が操作のたびに呼びます)
- ティック制では、`Fuzz::commands_per_step(n)` で1ステップの手数に上限を付けます

### 画面とテストで同じ遊び手を使う

画面の相手役(ほかの席を動かす・自動で進める)にも、同じ遊び手を使えます。遊び手をルールのクレートの `src/bot.rs` に純粋な関数として置き、テストではそれを `Policy` で包みます。`testing::Policy` はテスト補助なので、画面やルールのクレートからは使いません。

```rust
// src/bot.rs(ルールのクレート。omochabox だけを使う)
pub struct Builder;
impl Builder {
    /// 自分の見え方だけを読んで、次の手を返す(出す手がなければ None)
    pub fn decide(v: &View, me: Seat) -> Option<Command> { /* … */ }
}

// tests/common/mod.rs(テスト。Policy で包む)
impl Policy<Rules> for Builders {
    fn choose(&mut self, _: &mut Rng, s: &Game) -> Option<Command> {
        waiting_for(s).into_iter().find_map(|me| Builder::decide(&view(s, Some(Role::Seat(me))), me))
    }
}

// view/src/main.rs(画面。人でない席に当てる)
let c = Builder::decide(&view(game, Some(Role::Seat(s))), s);
```

- 遊び手の中で乱数が要るときは、「いつ考えるか」などを呼ぶ側に決めてもらう(引数で受ける)。テストは渡された `Rng` から、画面は時間から決めます
- 受理の検査(置けるか・買えるか)はルールと同じ公開関数を呼びます([14 章](14-design.md))
- 見本: `examples/game/rts/skirmish`・`boardgame/frontier`・`roguelike/delve` の `src/bot.rs`

## 11.2 先読みする遊び手と乱数の未来

先を試して選ぶ遊び手は、`testing::Lookahead` で状態を複製し、コマンドとステップを試します。

```rust
fn safe(&self, s: &Crossing, seed: u64, dir: Option<Dir>) -> bool {
    let mut look = Lookahead::<Rules>::reseeded(s, seed); // 乱数を差し替えた写し
    if let Some(dir) = dir {
        look.command(Command::Hop { dir });
    }
    look.steps(self.look);
    !look.events().iter().any(|e| matches!(e, Event::Died { .. }))
}
```

- `Lookahead::new` は乱数ごと複製します。乱数の未来(次に現れる巣・次の賞品)まで見えてしまいます
- `Lookahead::reseeded` は、ルール集合に実装した `Reseed` で乱数を差し替えます。未来は見えません
- 1手の候補どうしは、同じシードで比べます

```rust
impl omochabox::Reseed for rules::Rules {
    fn reseed(state: &mut Crossing, seed: u64) {
        state.rng = Rng::new(seed);
    }
}
```

- 乱数から**すでに作った**見えない未来(混ぜ終えた山札の順・作り置いた次の駒など)は、乱数を入れ替えても伏せられません。`reseed` の中で、それも新しい乱数で作り直します(山札を混ぜ直すなど)

## 11.3 計測: 数えるところまで

```rust
let runs = Fuzz::<Rules>::new()
    .seeds(0..100)
    .steps(10_000)
    .determinism(false)   // 計測では二度流しを省いてよい
    .stop_on_finished()
    .policy(Cautious::new())
    .run();

println!("{}", Tally::of(&runs));
println!("{}", Tally::of_by(&runs, |r| Tally::label_with(r, "lives")));
```

- `Tally::of` は結果のラベルで数え、決着の整数の属性の最小・中央・最大・平均を出します
- `Tally::of_by` と `label_with` で、ラベルを属性で分けられます(`clear` を残機で分ける、`gameover` を死因で分ける)
- 自前のループで数えるときは `Tally::record`、出来事の回数は `Tally::count` です。`BTreeMap` で数え上げを手書きしません
- シードが多いときは `testing::parallel(1..=1000, 0, |seeds| Fuzz::…seeds(seeds)…run())` でコアの数に分けて流せます。シードの順につなげて返すので、1つのスレッドで流したのと同じ結果になります
- 選択の幅(どのコマンドが使われたか・無効な操作の割合・選べる手の数)は `Choices` で数えます

```rust
let runs = Fuzz::<Rules>::from_start(start(4))
    .no_steps()
    .policy(Builders)
    .options(|g| choices_of(g).len()) // 選べる操作の数(数え方は作り手が決める)
    .ignored(|ev| ev.iter().any(|e| matches!(e, Event::Ignored { .. })))
    .stop_on_finished()
    .run();
println!("{}", Choices::of(&runs));
```

  コマンドごとの回数と割合、使われなかったコマンド、無効の割合、選べる手の数の分布と「1手しかなかった」割合が並びます
- 戦略どうしの相性は `Matchup` で総当たりの表にします

```rust
let names = Strategy::ALL.map(Strategy::name);
let table = Matchup::play(&names, |red, blue| {
    Fuzz::<Rules>::new()
        .policy(Match::new(Strategy::ALL[red], Strategy::ALL[blue]))
        .stop_on_finished()
        .run()
        .iter()
        .map(|r| Side::of(r, "red", "blue")) // 決着の順位から勝ち負け
        .collect::<Vec<_>>()
});
println!("{table}");
```

  行(先の陣営)から見た勝率の行列、戦略ごとの全体の勝率、先の陣営の勝率(陣営の偏り)、支配される戦略(どの相手にも勝率が劣る)、三すくみが並びます
- 3人以上の卓は `Seating` で、席ごとに作戦を割り当てた並びを総当たりします

```rust
let names = Style::ALL.map(Style::name);
let seats = ["p1", "p2", "p3", "p4"];
let table = Seating::play(&names, 4, Seating::every_lineup(names.len(), 4), |lineup| {
    Fuzz::<Rules>::from_start(start(4))
        .no_steps()
        .policy(Lineup::new(lineup)) // 席ごとの作戦で打つ遊び手
        .stop_on_finished()
        .run()
        .iter()
        .map(|r| Seating::placing(r, &seats)) // 決着の順位から
        .collect::<Vec<_>>()
});
println!("{table}");
```

  作戦ごとの1位率と平均順位、席ごとの1位率(席順の偏り)、同じ卓の2席を比べた勝率の表(支配・三すくみ)が並びます
- 途中の展開(逆転・接戦)は、`Fuzz::trace` で陣営ごとの優勢度を記録し、`Tally::swings` で数えます

```rust
let runs = Fuzz::<Rules>::new()
    .policy(Match::new(red, blue))
    .trace(|s: &Battlefield| vec![strength(s, Team::Red), strength(s, Team::Blue)])
    .stop_on_finished()
    .run();
let mut tally = Tally::of(&runs);
tally.swings(&runs, 50); // 差が 50 以下を接戦と数え、その中の入れ替わりは逆転にしない
println!("{tally}");
```

  出力には、逆転回数 `lead_changes`・接戦の割合 `close_pct`・逆転の幅 `comeback` などが並びます。名前の一覧は [テスト補助](../reference/testing.md) の「展開の推移」にあります。優勢度に何を使うか(体力の合計・得点など)は作り手が決めます
- ゲームの広がり(遊び手がどれだけ違う局面にたどり着くか)は、`Fuzz::reach` で状態の表記を記録し、`Reach` で数えます

```rust
let runs = Fuzz::<Rules>::from_start(start(2))
    .no_steps()
    .policy(Builders)
    .reach(|g: &Game| format!("{:?}{:?}", g.vertices, g.edges)) // 建物と街道の配置だけを区別する
    .stop_on_finished()
    .run();
println!("{}", Reach::of(&runs));
```

  到達した異なる状態の数、1回の実行あたりの数、最後の実行で新しい状態を見つけた割合(0 に近ければ頭打ち)が並びます。何を「同じ状態」と見なすかは表記で作り手が決めます
- 結果のラベルが1種類の順位のゲームは、`status.ranking()` を読んで数えます([第3回](02-3-auction.md))

**判断は作り手がします**。omochabox は測るところまでです。チュートリアルでは、次のような事実が分かりました。

| 回 | 分かったこと |
|---|---|
| 第1回 | 前を見る遊び手でクリア 23・ゲームオーバー 77。先読みを深くしてもほとんど変わらない |
| 第2回 | 決まった選び方どうしは必ず引き分け。読みのない遊び手どうしでは勝負にならない |
| 第3回 | 見積もりどおりに入札するとほとんど儲からない |
| 第4回 | ヌシ戦は剣と薬3つで勝ち 58、薬なしで 0(戦闘だけのルール集合で測った) |
| 第5回 | 同じ遊び手どうしで p1 39・p2 38・引き分け 23。席に偏りがない |

結果が偏るとき、ルールの穴か、遊び手の作りか、ゲームデザインかを分けて考えます。ルールの穴(不変条件の破れ・届かない分岐)なら直し、遊び手の作りなら遊び手を直し、デザインなら作り手が決めます。

## 11.4 遊び手の操作列を台本にする

気になった1回の遊びは、`FuzzRun::scenario` で台本(`@T コマンド` の列)にして残せます。

```rust
let runs = Fuzz::<Rules>::new()
    .seeds([0])
    .stop_on_finished()
    .policy(Fixed::new([Command::Start { seed }]).then(Cautious::new()))
    .run();
print!("{}", runs[0].scenario());
```

- 開始のコマンドで局面を作るゲームは、`Fixed::new([start]).then(遊び手)` で始めます(`from_start` で作った局面は台本に書けないため)
- 長い対局の期待ログは、台本の先頭に `#!format brief` と `#!quiet` を書いて短くします
- 条件を満たす最初の実行を探すなら `Fuzz::find` です(クリアした1回、など)

## やりたいこと別の見本

- `Fuzz` と遊び手: `examples/tips/fuzz`

## 次へ

[12. 表示とランタイム](12-runtime.md)では、ルールに文言と画面を付ける方法を説明します。
