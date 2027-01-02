# 6. 隠れ情報と役割

[目次](README.md) / 前: [5. 進行と決着](05-status.md) / 次: [7. 決定論](07-determinism.md)

手札や伏せた札は、見せてはいけない人のログや画面に漏れやすい情報です。この章では、誰に何が見えるかをルールとして書き、ログ・遊び手・通信で守る方法を説明します。

## 6.1 誰に何が見えるかはルール

手札・伏せた札・落札した品の値打ちのような隠れ情報は、表示の都合ではなく**ゲームのルール**です。ルール集合の型に `omochabox::Visibility` を実装して書きます(任意)。

```rust
impl omochabox::Visibility for rules::Rules {
    type Role = Role;

    /// その状態でありうる役割(観戦者と各席。審判は入れない)
    fn roles(state: &Auction) -> Vec<Role> { /* … */ }

    /// イベントの見え方
    fn event_scope(event: &Event) -> omochabox::Scope<Role, Event> { /* … */ }

    /// コマンドの行の見え方(既定は「仕込みは審判だけ、ほかは全員」)
    fn command_scope(command: &rules::Command) -> omochabox::Scope<Role, rules::Command> { /* … */ }
}
```

## 6.2 役割

- 役割は観戦者・各席などです。名前は `spectator` / `p1` のように、台本の `#!as`・CLI の `--as`・`Status::awaiting_from` と同じ表記にします
- **審判は役割に入れません**。役割を指定しない見る人が審判で、常に全部を見ます
- 役割の列挙は `#[derive(omochabox::Arg)]` で書きます。値を包む列挙子(`Seat(Seat)`)は中身の表記で読み書きされます

```rust
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "役割")]
pub enum Role {
    Spectator,
    Seat(Seat),
}
```

- 人数が変わるゲームでは、`roles(state)` が状態から人数の内の席を返します([第3回](02-3-auction.md))

## 6.3 見え方の3通り

| `Scope` | 意味 | 例 |
|---|---|---|
| `All` | 全員に元の値 | 開いた札・落札者と落札額・決着 |
| `Only(役割の列)` | その役割と審判だけ。ほかには何も見えない | 落札した品の値打ち・本人の `Ignored` |
| `Redacted { full, others }` | `full` の役割と審判には元の値、ほかには伏せた値 `others` | 伏せて出した札(ほかには「出した」ことだけ)・シード |

伏せた値は**イベントの型で表します**。伏せたい中身を `Option` にして、ほかの役割には `None` を見せます。

```rust
Event::Played { seat, .. } => Scope::Redacted {
    full: vec![Role::Seat(*seat)],
    others: Event::Played { seat: *seat, card: None },
},
```

`Redacted` と `Only` の選び方: ほかの人に「何かが起きた」ことを見せてよいなら `Redacted`、起きたことさえ見せないなら `Only` です。

`event_scope` の `match` に `_` を使わずに全部の列挙子を書くと、イベントを足したときに見え方の書き忘れがコンパイルエラーになります。

## 6.4 コマンドの行

台本の操作の行(`play p1 5`)も、ほかの役割のログに出ます。引数だけを伏せる手段はないので、隠したい引数を含むコマンドは**行ごと**本人だけにします。

```rust
fn command_scope(command: &rules::Command) -> omochabox::Scope<Role, rules::Command> {
    match command {
        rules::Command::Play { seat, .. } => omochabox::Scope::Only(vec![Role::Seat(*seat)]),
        rules::Command::Start { .. } => omochabox::Scope::Only(Vec::new()), // シードは審判だけ
    }
}
```

行が見えない役割のログには、見出しと、その役割に見える結果だけが出ます。仕込みのコマンド(`staging`)の行と、そこから出たイベントは、既定で審判だけです。

## 6.5 見え方の関数とログ

見え方は、ゲーム側の1つの純粋関数にまとめます。

```rust
/// 役割 `role` から見た状態(`None` は審判)
pub fn view(state: &Duel, role: Option<Role>) -> View { /* … */ }
```

- `show` の文言(`NarrateAs::state_as`)・画面・遊び手が、同じ `view` を使います
- 登録は `Entry::with_roles::<表示の型>("名前")`。CLI の `--as p1` か台本の先頭の `#!as p1` で、その役割から見たログになります
- 同じ操作の台本を、審判・席・観戦者の3つの期待ログで持つと、見え方そのものがテストになります([第2回](02-2-duel.md))
- 全部のイベントについて「本人以外に見えない」を確かめるには、`Scope::seen_by(Some(&role))` を使います

## 6.6 遊び手は自分の見え方だけを読む

遊び手(`Policy`)は状態全体を受け取ります。そのままでは相手の手札が読めてしまいます。ずるをした遊び手の計測は当てになりません。

見え方の関数を `omochabox::Observe` としてルール集合に実装すると、`testing::RolePolicy` で遊び手を書けます。この遊び手が受け取るのは、自分の見え方と、自分に見えたイベントだけです。`testing::Seats` で席に並べて遊ばせます。状態全体を渡さないので、約束ではなく型で守れます。

```rust
impl omochabox::Observe for rules::Rules {
    type View = View;
    fn view(state: &Duel, role: Option<&Role>) -> View {
        view(state, role.copied()) // 6.5 の関数をそのまま使う
    }
    fn may_issue(command: &Command, role: &Role) -> bool {
        match command {
            Command::Play { seat, .. } => *role == Role::Seat(*seat), // 自分の席だけ
            Command::Start { .. } => false,                           // 開始は誰も出せない
        }
    }
}

let seats = Seats::<Rules>::new()
    .seat(Role::Seat(Seat::P1), |rng: &mut Rng, role: &Role, v: &View| choose(rng, role, v))
    .seat(Role::Seat(Seat::P2), greedy);
Fuzz::<Rules>::new().policy(Fixed::new([Command::Start { seed: 7 }]).then(seats)).run();
```

- 聞くのは入力待ちで待っている役割(`Status::awaiting_from` の名前)だけ。名前がなければ座っている全員に、乱数で決めた席から順に聞きます
- `RolePolicy::choose` には、前に選んでから**その役割に見えたイベント**(`Visibility::event_as`。伏せた値は伏せたまま)も渡ります。直前に何が起きたかを見て選べます
- 遊び手が出してはいけないコマンド(`may_issue` が偽)を選ぶと、`Fuzz` は失敗します
- 画面にも出す対戦相手は `omochabox-bot` の `Bot` で書き、`.bot(役割, 対戦相手)` で席に着けます([11 章](11-policy.md#画面とテストで同じ遊び手を使う))
- 状態全体を見る遊び手でも、`Policy::observe` で起きたイベントを受け取れます

乱数の未来(次に引く札)も見えてはいけないものです。先読みには `Lookahead::reseeded` を使い、`Reseed` で乱数を差し替えます。「次に何が出るか」を状態に並べると、乱数を差し替えても見えたままです。引くときに乱数で決める形にします([14.10](14-design.md#1410-乱数の未来を状態に並べない))。

## 6.7 通信で本当に隠す

ロックステップの通信([第5回](02-5-paint.md))では、全員が状態全体を持ちます。伏せた値も相手のプログラムからは見えます。本当に隠すには、正本を持つ側(ホスト)が役割ごとの見え方だけを送ります(`net::Host` / `net::Client`。[13.7](13-online.md#137-見え方だけを送る))。コマンドの引数(伏せて出した札)も、ホストにしか届かないので相手には見えません。

## 次へ

[7. 決定論](07-determinism.md)では、同じ操作から必ず同じ結果を出すための決まりを説明します。
