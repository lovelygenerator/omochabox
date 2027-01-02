# 5. 進行と決着

[目次](README.md) / 前: [4. 時間の進め方](04-time.md) / 次: [6. 隠れ情報と役割](06-visibility.md)

台本やテストが「決着まで進める」には、ゲームが今どうなっているかを外周が知る必要があります。この章では、入力待ちと決着の伝え方を説明します。

## 5.1 `#[rule(status)]`

外周(台本・`Fuzz`・計測・画面)にゲームの進み具合を伝える関数です。宣言は任意ですが、宣言すると `advance`・`step until …`・`stop_on_finished`・結果の集計が使えます。

```rust
#[rule(status)]
pub fn status(state: &Duel) -> omochabox::Status {
    match state.phase {
        Phase::Ready => omochabox::Status::awaiting(),
        Phase::Bidding if state.both_played() => omochabox::Status::Running,
        Phase::Bidding => {
            omochabox::Status::awaiting_from(state.waiting().iter().map(Seat::to_string))
        }
        Phase::Finished => { /* 下の 5.2 */ }
    }
}
```

| 状態 | 作り方 | 意味 |
|---|---|---|
| 進行中 | `Status::Running` | ステップを進めれば何かが起きる |
| 入力待ち | `Status::awaiting()` / `awaiting_from(["p2", "p3"])` | 誰かの操作を待っている。待っている役割が分かれば名前で渡す |
| 決着 | `Status::finished("clear").attr(..).ranked(..)` | 終わった |

待っている役割の名前は、台本の `#!as`・CLI の `--as`・`Visibility` の役割と同じ表記にします。読むときは `status.awaiting_roles()` です。

## 5.2 決着の形: ラベル・属性・順位

```rust
// 1人用: 結果の種類と、添える値
omochabox::Status::finished("clear")
    .attr("score", i64::from(state.score))
    .attr("lives", i64::from(state.lives))

// 2人: 勝ち負けと順位
omochabox::Status::finished("p1_win")
    .attr("p1", 12)
    .attr("p2", 9)
    .ranked([["p1"], ["p2"]])

// 順位のゲーム: ラベルは1種類、同点は同じ組
omochabox::Status::finished("finished")
    .attr("p1", 25)
    // …
    .ranked(vec![vec!["p4"], vec!["p2", "p3", "p5"], vec!["p1"]])
```

- **結果のラベル**は短い種類だけ(`clear` / `gameover` / `p1_win` / `draw`)。集計で数えます
- **属性**は名前と値(整数か文字列)。得点・残機・死因など
- **順位**は上位からの組の列。同順位は同じ組に入れます。順位のないゲームは付けません

整形ログには `■ finished: clear (score=1230 lives=2)`、順位があれば `rank p4>p2=p3=p5>p1` と出ます。jsonl では `attributes` と `ranking` の項目になります。

ラベルに値を詰めない理由は [15.2](15-naming.md#152-結果のラベルに値を詰めない)。

## 5.3 台本で決着まで進める

| 書き方 | 止まるところ |
|---|---|
| `advance` | 入力待ちか決着 |
| `step until awaiting max N` | 入力待ちか決着(N ステップを超えるとエラー) |
| `step until finished max N` | 決着(N を超えるとエラー) |
| `step until clock T max N` | 時刻 T 以上・入力待ち・決着のどれか(`#[rule(clock)]` が要る) |

`max` は必須です。条件に届かないまま回り続ける台本を防ぎます。`#[rule(status)]` を宣言していないルール集合でこれらを書くと、台本を読むときにエラーになります。

ターン制では、全員の操作の後に `advance` を書くのが基本の形です。

```
start 4 7
bid p1 6
bid p2 9
bid p3 0
bid p4 11
advance
```

## 5.4 テストと計測で使う

```rust
let runs = Fuzz::<Rules>::new()
    .seeds(0..100)
    .stop_on_finished()       // 決着したらそのシードを終える
    .policy(Pair([Strategy::Match, Strategy::Random]))
    .run();

println!("{}", Tally::of(&runs));                                   // 結果のラベルで数える
println!("{}", Tally::of_by(&runs, |r| Tally::label_with(r, "lives"))); // ラベルを属性で分ける
```

- `FuzzRun::result()` で結果のラベル、`FuzzRun::status` で属性と順位が読めます。`stop_on_finished` の有無によらず、最後の状態から作ります
- 網羅のテストでは `Coverage::assert_results(&["clear", "gameover"])` で、全部の結果が一度は出たかを確かめます
- 順位で数えたいときは、`status.ranking()` を読んで `Tally::count` で数えます([第3回](02-3-auction.md))

## 次へ

[6. 隠れ情報と役割](06-visibility.md)では、人によって見えるものが違うゲームの書き方を説明します。
