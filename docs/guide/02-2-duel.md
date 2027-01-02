# 第2回 伏せて出す数字の勝負(2人・ターン制)

[目次](README.md) / [2. チュートリアル](02-tutorial.md) / 前: [第1回](02-1-frog.md) / 次: [第3回](02-3-auction.md)

2人が 1〜8 の札を1枚ずつ持ちます。毎回めくられる賞品の札に対して、2人が札を伏せて出し、大きいほうが賞品を取ります。同じ数なら賞品は次の回へ持ち越します。8回の合計で勝ち負けを決めます。完成品は `examples/tutorial/02-duel/`。

```sh
cargo run -p tutorial-duel -- duel examples/tutorial/02-duel/scenarios/round.scn              # 審判から見る
cargo run -p tutorial-duel -- duel examples/tutorial/02-duel/scenarios/round.scn --as p1      # p1 から見る
cargo run -p tutorial-duel-view                                                               # 画面で遊ぶ(1〜8 のキー)
cargo test -p tutorial-duel
```

この回で覚えること:

- 2人の同時の入力: 2人とも出すまで結果を出さない
- 入力待ち: 誰を待っているかを外周に伝える(`Status::awaiting_from`)
- 隠れ情報: 誰に何が見えるかをルールとして書く(`Visibility`)
- 同じ台本を、見る人ごとのログで読む(`#!as`)
- 遊び手は自分に見えるものだけから選ぶ

## 5つの問い

| 問い | 答え | 第1回との違い |
|---|---|---|
| 状態は何か | 2人の手札・伏せて出した札・まだめくっていない賞品・今の賞品と持ち越し・得点・乱数 | 席ごとの値が並ぶ |
| 誰がいつ操作するか | 毎回、2人とも1枚ずつ。順は問わない。出していない人を待つ | 操作する人が2人。コマンドに席の引数が付く |
| 時間はどう進むか | ターン制。2人が出したら次のステップで開く | 時間は勝手に進まない |
| 誰に何が見えないか | 開く前の相手の札(観戦者にも)。次の賞品(誰にも) | **隠れ情報がある** |
| どう終わるか | 8回で終わり。`p1_win` / `p2_win` / `draw`。属性に得点、順位 | 勝ち負け・引き分け |

## 席とコマンド

席は `p1` / `p2` と書きます。中身は 0 始まりの番号で、表記だけ 1 始まりにします。

```rust
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, omochabox::Arg)]
#[arg(prefix = "p", offset = 1, max = 2, what = "席")]
pub struct Seat(pub u8);
```

コマンドは `start <seed>` と `play <席> <札>` の2つです。`play` は札を伏せて置くだけで、勝ち負けは決めません。

```rust
/// R-010 伏せて出す(開くのはステップ。2人とも出すまで結果は出ない)
#[rule(command)]
pub fn play(mut state: Duel, seat: Seat, card: Card) -> Outcome {
    if let Some(r) = state.not_bidding() {
        return ignored(state, Some(seat), r);
    }
    let i = seat.index();
    if state.played[i].is_some() {
        return ignored(state, Some(seat), Ignore::AlreadyPlayed);
    }
    if !state.hands[i].has(card) {
        return ignored(state, Some(seat), Ignore::NotInHand);
    }
    state.hands[i] = state.hands[i].without(card);
    state.played[i] = Some(card);
    Outcome::only_event(state, Event::Played { seat, card: Some(card) })
}
```

札は 1〜8 の数だけを書きます(`play p1 5`)。接頭辞のない番号は `derive(Arg)` で書けないので、`Card` の `Display` / `FromStr` は手で書いています。範囲の外(`play p1 9`)は、ルールに届く前に台本の読み込みのエラーになります。

## 2人そろったら進む

開くのはステップのルールです。`step_when` を「2人とも出した」にすると、1人目が出しただけの `step` は何もしません。

```rust
/// R-020 開く。`step_when` が「2人とも出した」ときだけ呼ぶ
#[rule(on_step, order = 10)]
pub fn reveal(mut state: Duel) -> Outcome { /* 比べて得点・持ち越し、次の賞品か決着 */ }

#[rule(step_when)]
pub fn step_when(state: &Duel) -> bool {
    state.both_played()
}
```

開く処理は2人の札だけを見るので、**どちらが先に出しても結果は同じ**です。テストで2人の順を入れ替えて確かめています(`tests/invariants.rs` の `出す順を入れ替えても結果は同じ`)。

外周に「誰を待っているか」を伝えるのは `#[rule(status)]` です。出していない席だけを名前で渡します。

```rust
#[rule(status)]
pub fn status(state: &Duel) -> omochabox::Status {
    match state.phase {
        Phase::Ready => omochabox::Status::awaiting(),
        Phase::Bidding if state.both_played() => omochabox::Status::Running,
        Phase::Bidding => {
            omochabox::Status::awaiting_from(state.waiting().iter().map(Seat::to_string))
        }
        Phase::Finished => { /* p1_win / p2_win / draw と得点・順位 */ }
    }
}
```

台本では `step until awaiting max 1`(入力待ちか決着まで進める。上限つき)や `advance` で、次に入力を待つところまで進めます。

```
start 7
play p1 3
step                         # 何も起きない(p2 を待つ)
play p2 5
step until awaiting max 1    # 開いて、次の賞品をめくる
```

時計(`#[rule(clock)]`)を回の番号にしているので、ログの見出しは `[回 2]` のようになります。時計は「操作の後の時刻」なので、1回目を開いた結果は `[回 2]` の見出しの下に出ます。

## 誰に何が見えるか

隠れ情報は表示の都合ではなく**ゲームのルール**です。ルール集合の型に `Visibility` を実装して、イベントとコマンドの見え方を書きます。

```rust
impl omochabox::Visibility for rules::Rules {
    type Role = Role; // spectator / p1 / p2

    fn roles(_: &Duel) -> Vec<Role> {
        vec![Role::Spectator, Role::Seat(Seat::P1), Role::Seat(Seat::P2)]
    }

    fn event_scope(event: &Event) -> omochabox::Scope<Role, Event> {
        use omochabox::Scope;
        match event {
            // 出した札は本人だけ。ほかの役割には「出した」ことだけ
            Event::Played { seat, .. } => Scope::Redacted {
                full: vec![Role::Seat(*seat)],
                others: Event::Played { seat: *seat, card: None },
            },
            // シードからは賞品をめくる順が分かるので、審判だけ
            Event::Started { .. } => Scope::Redacted {
                full: Vec::new(),
                others: Event::Started { seed: None },
            },
            Event::Ignored { seat: Some(seat), .. } => Scope::Only(vec![Role::Seat(*seat)]),
            // 開いた札・得点・決着は全員
            _ => Scope::All,
        }
    }

    fn command_scope(command: &rules::Command) -> omochabox::Scope<Role, rules::Command> {
        match command {
            // 引数だけは伏せられないので、行ごと本人だけ
            rules::Command::Play { seat, .. } => omochabox::Scope::Only(vec![Role::Seat(*seat)]),
            rules::Command::Start { .. } => omochabox::Scope::Only(Vec::new()),
        }
    }
}
```

- 見え方は3つです。`Scope::All` は全員、`Scope::Only(役割)` はその役割と審判だけに見えます。`Scope::Redacted { full, others }` は、ほかの役割に伏せた値を見せます
- 伏せた値はイベントの型で表します(`card: Option<Card>` の `None`)
- 審判(役割を指定しない見る人)は常に全部を見ます。役割の一覧には入れません
- 実際の見本では `_` を使わずに全部の列挙子を書いています。イベントを足したとき、見え方の書き忘れがコンパイルエラーになるからです

役割の列挙も `derive(Arg)` で書きます。値を包む列挙子(`Seat(Seat)`)は中身の表記(`p1`)で読み書きされます。

```rust
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "役割")]
pub enum Role {
    Spectator,
    Seat(Seat),
}
```

## 見る人ごとのログ

CLI の `--as p1` か、台本の先頭の `#!as p1` で、その役割から見たログになります。`round.scn` と同じ操作を p1 から見たのが `round_p1.scn` です。

```
[回   1] > play p1 3  (line 5)
         ・p1 が 3 を伏せて出した
[回   1] > show  (line 7)
         → 1回目 賞品 8 / 残りの賞品 1 2 3 4 5 6 7
         → p1 0 点 / 開いていない札 1 2 4 5 6 7 8 / 出した: 3
         → p2 0 点 / 開いていない札 1 2 3 4 5 6 7 8
[回   1]
         ・p2 が札を伏せて出した
[回   2]
         ・開く: p1 3 / p2 5
         ・p2 が 8 点を取った
```

p2 の `play` の行は見えず、見出しと「札を伏せて出した」だけが出ます。`show` の文言は `NarrateAs::state_as` で役割ごとに作ります。見え方は `view(state, Option<Role>) -> View` という1つの関数にまとめ、`show`・画面・遊び手が同じ関数を使います(`None` が審判)。

```rust
impl NarrateAs for DuelText {
    fn state_as(s: &Duel, role: &Role) -> Vec<String> {
        lines(&view(s, Some(*role)))
    }
}

pub const ENTRIES: &[Entry] = &[Entry::with_roles::<DuelText>("duel")];
```

期待ログは審判・p1・観戦者の3つを持ち、見え方の違いがそのままテストになっています。さらに `tests/invariants.rs` では、遊び手どうしの全部のイベントについて「伏せた札が本人以外に見えない」ことを `Scope::seen_by` で確かめています。

## 遊び手は自分の見え方だけを読む

遊び手(`Policy`)は状態全体を受け取ります。そのままでは相手の伏せた札が読めてしまうので、見本では**自分の見え方だけから選ぶ**約束にしています。

```rust
Phase::Bidding => {
    let waiting = s.waiting();
    if waiting.is_empty() {
        return None; // 2人とも出した。ステップで開く
    }
    let seat = rng.pick(&waiting);
    let v = view(s, Some(Role::Seat(seat))); // 自分の見え方だけ
    let card = self.0[seat.index()].choose(rng, &v, seat);
    Some(Command::Play { seat, card })
}
```

ずるをする遊び手は計測の数字を狂わせますが、テストでは気づきにくいので注意します。

計測(100 シード)では、でたらめどうしは p1 44・p2 47・引き分け 9 で、席による偏りはありませんでした。決まった選び方どうし(いつも賞品に近い札を出す、など)は、毎回同じ札を出して全部持ち越すので必ず引き分けになります。このゲームの面白さは相手の読みにあり、読まない遊び手どうしでは勝負になりません。

## 仕様の穴と直したこと

- **次の賞品を状態に並べない**: 初めは賞品の山を `start` で混ぜて状態に持つ予定でした。それでは次の賞品が乱数の未来ではなく状態にあり、先読みの遊び手から隠せません(`Reseed` で乱数を差し替えても見えたまま)。残りの賞品を集合で持ち、めくるときに乱数で引く形にしました
- **シードも隠れ情報**: シードから賞品の順が分かるので、`start` の行と `Started` のシードは審判だけにしました

## 画面

`tutorial-duel-view` では、自分が p1 で、1〜8 のキーで札を出します。相手(p2)は画面の側の相手役で、自分の見え方から手札をでたらめに出します(相手役はルールではないので画面に置きます)。V キーで見る人を 審判 → p1 → p2 → 観戦者 と切り替えると、開く前の札が「?」になるかどうかが変わります。

## 制約: 通信では隠せない

伏せるのはログと表示までです。第5回のロックステップの通信は全員が状態全体を持つので、相手のプログラムからは伏せた札が見えます。本当に隠すには、正本を持つ側(サーバ)が役割ごとの見え方だけを送る仕組みが要ります(今は持っていません)。

## まとめ

- 同時の入力は「出すだけのコマンド」と「そろったら開くステップ」に分ける。出した順は結果に効かない
- 誰を待つかは `Status::awaiting_from` で伝える。台本は `step until awaiting` / `advance` で進める
- 隠れ情報はルール。`Visibility` でイベントとコマンドの見え方を書き、伏せた値はイベントの型で表す
- 見え方は `view(state, Option<Role>)` の1つの関数にまとめ、表示・画面・遊び手が使う

## 次へ

[第3回](02-3-auction.md)では、人数が 3〜5 人に増え、結果が一部の人にだけ見えるゲームを作ります。
