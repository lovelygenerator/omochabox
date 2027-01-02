# 第3回 封をした入札の競り(3〜5人・ターン制)

[目次](README.md) / [2. チュートリアル](02-tutorial.md) / 前: [第2回](02-2-duel.md) / 次: [第4回](02-4-errand.md)

3〜5人が、出品される品に封をした入札をします(0 は見送り)。いちばん高い人が落札して入札額を払い、品の本当の値打ちを知ります。最高額が同額なら品は流れます。6品の後、所持金 + 落札した品の値打ちの合計で順位を決めます。完成品は `examples/tutorial/03-auction/`。

```sh
cargo run -p tutorial-auction -- auction examples/tutorial/03-auction/scenarios/round.scn            # 審判から見る
cargo run -p tutorial-auction -- auction examples/tutorial/03-auction/scenarios/round.scn --as p2    # 負けた p2 から見る
cargo run -p tutorial-auction-view -- --players 4                                                    # 画面で遊ぶ
cargo test -p tutorial-auction
```

この回で覚えること:

- 人数が変わる: 役割の一覧が状態で変わる
- 全員を同時に待つ
- 結果が一部の人にだけ見える
- 勝ち負けではなく順位で決着する(同点は同じ順位)

## 5つの問い

| 問い | 答え | 第2回との違い |
|---|---|---|
| 状態は何か | 人数・各席の所持金と落札した品・今の品と入札・乱数 | 席の数が決まっていない |
| 誰がいつ操作するか | 毎回、全員が1回ずつ入札する。入札していない全員を待つ | 待つ相手が1人とは限らない |
| 時間はどう進むか | ターン制。全員が入札したら次のステップで開く | 同じ |
| 誰に何が見えないか | 他人の入札額(全員から。決着の後も)。品の本当の値打ち(落札した人だけ) | 開いた後も見えないものがある |
| どう終わるか | 6品の後、合計の多い順。同点は同じ組。結果のラベルは `finished` だけ | 勝ち負けがない |

## 人数を `start` で決める

人数は `start <人数> <シード>` の引数です。席の配列は最大の5人分を持ち、人数の外の席は使いません。

```rust
pub struct Auction {
    pub phase: Phase,
    pub players: u8,             // 3〜5(始める前は 0)
    pub round: u8,               // 1〜6
    pub coins: [u32; 5],         // 人数の外は 0
    pub won: [Vec<Lot>; 5],
    pub lot: Option<Lot>,        // 今の品(見積もりと本当の値打ち)
    pub bids: [Option<u32>; 5],  // 封をした入札
    pub rng: Rng,
}
```

人数の外の席への入札は `Ignored(NoSuchSeat)`、人数が 3〜5 の外なら `Ignored(BadPlayers)` です。「人数の外の席は、所持金 0・入札なし・品なし」は不変条件として `check.rs` に書いています。

入札額は `u32` のままにしました。第2回の札と同じく数だけを書く値で、範囲(所持金まで)はルールで調べます。

## 全員を待つ

第2回の「2人を待つ」を、そのまま全員に広げます。

```rust
pub fn waiting(&self) -> Vec<Seat> {
    if self.phase != Phase::Bidding {
        return Vec::new();
    }
    self.seats().filter(|s| self.bids[s.index()].is_none()).collect()
}

#[rule(step_when)]
pub fn step_when(state: &Auction) -> bool {
    state.all_bid()
}

#[rule(status)]
pub fn status(state: &Auction) -> omochabox::Status {
    match state.phase {
        Phase::Ready => omochabox::Status::awaiting(),
        Phase::Bidding if state.all_bid() => omochabox::Status::Running,
        Phase::Bidding => {
            omochabox::Status::awaiting_from(state.waiting().iter().map(Seat::to_string))
        }
        Phase::Finished => { /* 下の「順位」 */ }
    }
}
```

開く処理(`open`)は入札額の集まりだけを見るので、入札した順は結果に効きません。テストでは全員の入札を逆の順に当てても同じ状態になることを確かめています。

## 一部の人にだけ見える結果

見え方は3通りです。

| もの | 見える人 | `Scope` |
|---|---|---|
| 入札額(`Bid`) | 本人だけ。ほかには「入札した」ことだけ | `Redacted` |
| 品の本当の値打ち(`Appraised`) | 落札した人だけ。ほかには何も見えない | `Only` |
| 落札者と落札額(`Sold`)・流れた(`Unsold`) | 全員 | `All` |

```rust
fn event_scope(event: &Event) -> omochabox::Scope<Role, Event> {
    use omochabox::Scope;
    match event {
        Event::Bid { seat, .. } => Scope::Redacted {
            full: vec![Role::Seat(*seat)],
            others: Event::Bid { seat: *seat, amount: None },
        },
        Event::Appraised { seat, .. }
        | Event::Ignored { seat: Some(seat), .. } => Scope::Only(vec![Role::Seat(*seat)]),
        // …(シードは審判だけ、ほかは全員)
    }
}
```

流れたときは「流れた」ことだけを出し、同額だった人も額も明かしません。負けた入札額は、決着の後も審判のログにしか残りません。

`Redacted` と `Only` の違いは、ほかの人に「何かが起きた」ことが見えるかどうかです。入札は全員がするものなので「p3 が入札した」は見せてよく、値打ちは「p4 の品の値打ちが分かった」ことさえ見せる必要がないので `Only` にしました。

## 役割の一覧が人数で変わる

`Visibility::roles` は状態を受け取ります。人数の内の席と観戦者を返します。

```rust
fn roles(state: &Auction) -> Vec<Role> {
    std::iter::once(Role::Spectator)
        .chain(state.seats().map(Role::Seat))
        .collect()
}
```

テストでは `roles()` が返す全部の役割について、入札額と値打ちが本人にしか見えないことを、3〜5人それぞれで確かめています。人数の外の席(4人のゲームの `--as p5`)で見ると、公開のイベントだけが見え、`show` は `NarrateAs::state_as` で「p5 その席はない」と出します。

負けた p2 から見たログ(`round_p2.scn`)では、他人の額と落札した品の値打ちが伏せてあります。

```
[品   1]
         ・p1 が入札した
[品   1] > bid p2 9  (line 6)
         ・p2 が 9 で入札した
…
[品   2]
         ・1品目は p4 が 11 で落札
         ・2品目: 見積もり 4
[品   2] > show  (line 12)
         → 4人 2品目 見積もり 4
         → p1 所持金 30 / 品 なし
         → p2 所持金 30 / 品 なし / 合計 30
         → p3 所持金 30 / 品 なし
         → p4 所持金 19 / 品 7→?
```

## 順位と同順位

決着は勝ち負けではなく順位です。結果のラベルは `finished` の1種類にし、順位は `Status::ranked` に組の列で渡します。同点の席は同じ組に入れます。

```rust
Phase::Finished => {
    let ranking: Vec<Vec<String>> = state
        .ranking() // 合計の多い順の組(同点は同じ組)
        .iter()
        .map(|g| g.iter().map(Seat::to_string).collect())
        .collect();
    state
        .seats()
        .fold(omochabox::Status::finished("finished"), |st, s| {
            st.attr(s.to_string(), i64::from(state.total(s)))
        })
        .ranked(ranking)
}
```

ログには `■ finished: finished (p1=25 p2=30 p3=30 p4=32 p5=30 rank p4>p2=p3=p5>p1)` のように出ます。

結果のラベルが1種類なので、`Tally::of` では「finished 100」としか数えられません。計測では、1位の組に入った席を `Tally::count` で数えました。

```rust
let mut t = Tally::new();
for r in &runs {
    let status = r.status.as_ref().expect("決着している");
    for seat in &status.ranking()[0] {
        t.count(seat.clone());
    }
}
```

## 計測で分かったこと

100 シードずつ流しました(遊び手はどれも自分の見え方だけから決めます)。

- でたらめどうしなら、どの人数でも1位が特定の席に大きく偏ることはない
- 見積もりどおりに入札すると、ほとんど儲からない(値打ちを知らないまま勝つほど損をしやすい)
- 同じ入札の仕方をする人が2人以上いると、同額で流れ続ける。「同額は流れる」という規則の性質で、ルールの穴ではない

## 画面

`tutorial-auction-view` では、自分が p1 で、額を数字で打って Enter で入札します(0 は見送り)。ほかの席は画面の側の相手役です。人数は `--players 3〜5`、V キーで見る人を 審判 → p1 → … → 観戦者 と切り替えます(人数で変わります)。

## まとめ

- 人数は状態の一部。役割の一覧(`roles`)も状態で変わる
- 全員を待つのは2人を待つのと同じ書き方(`awaiting_from` に全員を渡す)
- 見せ方は3通り: 全員(`All`)・伏せた値(`Redacted`)・本人だけ(`Only`)
- 順位は組の列(`ranked`)。結果のラベルは短い種類のまま

## 次へ

[第4回](02-4-errand.md)では1人用に戻り、村・森・戦闘のようにシーンが切り替わるゲームを作ります。
