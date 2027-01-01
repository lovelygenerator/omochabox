# 10. テストを組み立てる

[目次](README.md) / 前: [9. ログを読む](09-log.md) / 次: [11. 遊び手と計測](11-policy.md)

ルールは純粋関数なので、テストに画面もモックも要りません。omochabox のテストは4種類を組み合わせます。

| 種類 | 確かめること | 道具 |
|---|---|---|
| 単体テスト | 1つの計算式・1つのルール | `Rules::handle` / `Driver` |
| 不変条件 | 何をしても崩れてはいけないこと | `Fuzz` |
| 網羅 | 全コマンド・全イベント・全理由・全結果が一度は出たか | `Coverage` |
| スナップショット | 台本のログが期待どおりか | `assert_snapshots` |

## 10.1 単体テストは日本語の仕様文で名付ける

テストの名前は、そのまま仕様として読める文にします。

```rust
#[test]
fn 前進の得点はその命で初めて着いた行ごとに10点() {
    let mut d = driver();
    d.command(UP); // (6,1)
    d.command(Command::Hop { dir: Dir::Down });
    d.command(UP); // 同じ行にもう一度着いても増えない
    assert_eq!(d.state().score, 10);
}
```

`testing::Driver` は状態とイベントを持ち、`command` / `step` / `steps` / `line`(台本の1行)で進める進め役です。`check` に不変条件を渡すと、操作のたびに確かめます。局面を作りたいときは `state_mut` で状態を直接いじります(テストの中だけ)。

```rust
fn driver() -> Driver<'static, Rules> {
    Driver::<Rules>::new(Crossing::new(3)).check(|_, before, after, _| {
        check::transition(before, after)?;
        check::invariants(after)
    })
}
```

状態を受け渡しながら書きたいときは `Outcome::collect_into` で出来事を集めます。

```rust
let mut ev = Vec::new();
let mut s = Rules::handle(Duel::default(), Command::Start { seed: 3 }).collect_into(&mut ev);
s = Rules::step(s).collect_into(&mut ev);
```

## 10.2 不変条件と `Fuzz`

不変条件(いつも成り立つこと)は、ルールのクレートの `check.rs` に関数で書きます。これは仕様そのものなので、変えるときは人が見ます。

```rust
let runs = Fuzz::<Rules>::new()
    .seeds(1..=40)                    // 固定のシード
    .steps(1500)                      // 操作の数
    .command_chance(1, 3)             // コマンドを選ぶ割合(残りはステップ)
    .policy(Fixed::new([Command::Start { seed: 7 }]).then(random))
    .check_op(check_op)               // 操作ごとに不変条件
    .run();
```

`Fuzz` が既定でしていること:

- **ルール1つごとの確認**: ステップのルールを1つ当てるたびに不変条件を確かめる。間の状態で崩れるなら `check_each_rule(false)`([14.3](14-design.md#143-ルールは不変条件が成り立つ単位で分ける))
- **二度流し**: 各シードを2回流して一致を確かめる(決定論)
- **往復**: 生成したコマンドが台本の1行と往復できるか
- **生成漏れ**: `command` で作るとき、一度も作られないコマンドがあれば失敗。始めの局面から出せないコマンドは `uncovered(["start"])` で外す
- 失敗したら、シードと操作の履歴を出す。さらに、崩れが再び起きる範囲で操作を取り除いた**最小の再現手順**を台本の形(コマンドの1行と `step N`)で添える(`shrink(false)` で止める)。AI に直させるときは、この短い手順を渡す

`check_op` は直前の操作(`Op::Command(&c)` / `Op::Rule(名前)` / `Op::Step`)も受け取ります。「止まっている間のステップは何も変えない」のように、操作によって変わる条件を書けます。

```rust
fn check_op(op: Op<'_, Command>, before: &Duel, after: &Duel, events: &[Event]) -> Result<(), String> {
    if matches!(op, Op::Step | Op::Rule(_)) && !before.both_played()
        && (before != after || !events.is_empty())
    {
        return Err("2人そろう前のステップで状態が変わった".into());
    }
    check::invariants(after)
}
```

ランダムな操作には、範囲の外・2回目・受け付けない局面の操作も混ぜます。`Ignored` の全理由を出すためです。

## 10.3 網羅は `Coverage` で1本にまとめる

```rust
let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
    Event::Ignored { reason, .. } => Some(format!("ignored:{reason}")),
    Event::Died { cause, .. } => Some(format!("died:{cause}")),
    _ => None,
});
cover.add_runs(&runs);                                    // Fuzz の結果
cover.run_scenario(&source).unwrap();                     // 台本
cover.assert_all_commands();                              // 仕込み以外の全コマンド
cover.assert_events(&["Moved", "Died", "Finished"]);      // イベントの種類(列挙子の名前)
cover.assert_labels_each(Ignore::ALL, |r| format!("ignored:{r}"));
cover.assert_results(&["clear", "gameover"]);
```

- イベントの種類(列挙子の名前。`Debug` 表記の先頭)は何もしなくても数えます。種類より細かい区別(理由ごと・包んだイベントの中身)は `labeler` で付けるラベルで数えます
- `labeler` は1回だけ登録します。イベントにラベルを付けて数えます
- `Fuzz` の結果・台本・手書きのテストのイベント(`add_events`)を足し合わせられます
- 開始局面から始める台本を流すなら `Coverage::starts` で局面を登録します
- テストのファイルをまたいで合算はできないので、網羅のテストは1本(台本のテストのファイルなど)にまとめます

ランダムな操作では届かないもの(始める前の操作・待ち続けないと起きない時間切れ)は、台本で出します。

## 10.4 スナップショット

```rust
#[test]
fn すべての台本のログが期待どおり() {
    assert_snapshots(concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios"), |path, source| {
        ENTRIES[0].run(source).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    });
}
```

- ディレクトリの台本(`*.scn`)ごとにログを作り、`*.expected.txt` と比べます
- `ENTRIES[0].run` は台本の先頭の指定(`#!as` / `#!format` / `#!quiet` / `#!from`)どおりに流します
- 意図した変更のときだけ、出力を目で確かめてから `BLESS=1 cargo test -p <クレート> --test scenarios` で書き直します

## 10.5 新しいルールを足す順

1. 用語を決める(設計書の用語集)
2. ルールを書き、単体テストを日本語の仕様文で書く
3. 不変条件のテストの操作にコマンドを足す(足し忘れは `Fuzz` の生成漏れの検査で見つかる)。不変条件が変わるなら `check` を直す
4. 新しいイベントの文言を `Narrate` に足す(足し忘れはコンパイルエラー)
5. 台本を足し、ログを目で確かめてから期待ログを作る

## やりたいこと別の見本

- `Fuzz`: `examples/tips/fuzz`
- 台本のテスト: `examples/tips/scenario-test`

## 次へ

[11. 遊び手と計測](11-policy.md)では、プログラムに遊ばせて数値を確かめる方法を説明します。
