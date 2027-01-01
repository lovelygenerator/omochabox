# 第5回 2人の陣取り(リアルタイムの2人対戦・ティック制 + 通信)

[目次](README.md) / [2. チュートリアル](02-tutorial.md) / 前: [第4回](02-4-errand.md)

2人がそれぞれ筆を動かし、通ったマスを自分の色に塗ります。600 ティックの時間切れの時点で、塗ったマスが多いほうの勝ちです。完成品は `examples/tutorial/05-paint/`。

```sh
cargo run -p tutorial-paint -- paint examples/tutorial/05-paint/scenarios/bump.scn
cargo run -p tutorial-paint-view          # 画面で2人で遊ぶ(WASD + 左 Shift / 矢印 + 右 Shift)
cargo test -p tutorial-paint
```

この回で覚えること:

- 入力がいつでも来るゲームで、**届いた順や席の番号で有利不利を出さない**書き方(同時解決)
- 公平さをテストで確かめる(盤と操作を映して席を入れ替える)
- 通信で2人の状態を揃える(ロックステップ)・ずれを見つける・途中から加わる・差分だけを送る

## 5つの問い

第2回(ターン制の2人)と並べて比べます。

| 問い | 第2回 数字の勝負 | 第5回 陣取り |
|---|---|---|
| 状態は何か | 手札・伏せた札・賞品・得点 | 盤(各マスの色・岩)・2本の筆・残り時間・乱数 |
| 誰がいつ操作するか | 毎回2人とも1回ずつ。出していない相手を待つ | いつでも、何回でも。誰も待たない |
| 時間はどう進むか | 2人がそろったら1ステップ | ティックで勝手に進む。筆は3ティックごとに1マス(ダッシュ中は毎ティック) |
| 誰に何が見えないか | 開く前の相手の札 | なし |
| どう終わるか | 勝ち・負け・引き分け | 同じ(`p1_win` / `p2_win` / `draw`。属性に両者のマス数) |

## コマンドは意図だけを変える

コマンドは `start`・`steer <席> <向き>`・`dash <席>` の3つです。**コマンドは筆の位置もマスも変えません**。変えるのは「次に進む向き」と「ダッシュの開始」という意図だけです。

```rust
/// R-010 次の向きを決める(位置は変えない)
#[rule(command)]
pub fn steer(mut state: Paint, seat: Seat, dir: Dir) -> Outcome {
    if let Some(r) = state.not_playing() {
        return ignored(state, r);
    }
    state.brushes[seat.index()].next_dir = dir;
    Outcome::only_event(state, Event::Steered { seat, dir })
}
```

もしコマンドで筆を動かすと、同じティックに2人が同じマスを狙ったとき、先に届いたほうが取ります。届く順は通信の速さで決まるので、公平ではありません。

## 動きはステップでまとめて解決する(同時解決)

筆の移動とぶつかりは、ステップのルールで2本まとめて決めます。**ステップの初めの状態だけで2本の行き先を決め**、ぶつかりを判定してから、まとめて動かします。

```rust
/// R-030 筆が進む(同時解決: ステップの初めの状態で2本の行き先を決めてから動かす)
#[rule(on_step, order = 10)]
pub fn advance(mut state: Paint) -> Outcome {
    // 1・2: 進む筆と行き先(この時点の状態だけで決める)
    // 3: 盤の外・岩なら進まない
    // 4・5: 同じマスを狙う・入れ替わる形なら、どちらも進まない(Bumped)
    // 6: 止まっている相手のマスへは進めない
    // 7: 残った筆を動かして塗る
}
```

p1 を先に動かしてから p2 の行き先を決める、とは書きません。そう書くと、席の番号が小さいほうが有利になります。

同じティックに2人のコマンドが来たら、並び順の規則((席, 送信順) の昇順)で `step` の前に当てます。コマンドは別々の筆の意図しか変えないので、2人の間の順は結果に効きません。

## 公平さをテストで確かめる

盤は点対称に作ってあります(岩も点対称に置きます)。そこで、**盤と操作を点対称に映して席を入れ替えて流すと、毎ティックの状態も映したものになる**ことをテストで確かめます。

```rust
let mut a = Rules::handle(Paint::default(), Command::Start { seed }).state;
let mut b = Rules::handle(Paint::default(), Command::Start { seed }).state;
assert_eq!(b, a.mirror(), "岩は点対称");
for _ in 0..600 {
    for _ in 0..rng.below(3) {
        let c = random(&mut rng, &a);
        b = Rules::handle(b, mirror(&c)).state; // 映した操作(席も入れ替える)
        a = Rules::handle(a, c).state;
    }
    a = Rules::step(a).state;
    b = Rules::step(b).state;
    assert_eq!(b, a.mirror());
}
```

ルールのどこかに「p1 を先に」が紛れ込むと、このテストが落ちます。同じティックの2人のコマンドを、どちらから当てても同じ状態になることも別のテストで確かめています。

同じ遊び手どうしの 100 シードは p1 39・p2 38・引き分け 23 で、席に偏りはありませんでした。

## ルール1つごとに確かめない理由

この回では、時間を進めるルール(order 0)と、時間切れで決着するルール(order 20)を分けています。その間の状態では「600 ティック ⇔ 決着」が一瞬成り立ちません。`Fuzz` は既定でルール1つごとに不変条件を確かめるので、ここでは `.check_each_rule(false)` でステップ単位に確かめます。

第1回では着地の判定を1つのルールにまとめて、ルール1つごとの確認を残しました。どちらを選ぶかは読みやすさ次第です。時間を進めることと決着は別の関心なので、ここは分けたままにしました。

## 通信で揃える: ロックステップ

ルールのクレートは通信を知りません。通信は runtime の `net::Lockstep` が担います。全員が同じコマンド列を同じティックに当てれば、決定論によって全員が同じ状態になります。送るのはコマンドだけです。

```rust
// 2人の参加者(同じプロセスの中の通信路 Loopback でつなぐ)
let mut peers: Vec<_> = Loopback::group(2)
    .into_iter()
    .zip([PlayerId(1), PlayerId(2)])
    .map(|(net, me)| Lockstep::new(ValueRuntime::default(), net, me, &ids()))
    .collect();

// 1ティック: 各自がコマンドを出して end_turn → 受け取る → 全員がそろったら進む
for peer in &mut peers {
    peer.command(Command::Steer { seat: my_seat, dir });
    peer.end_turn();
}
for peer in &mut peers {
    peer.poll();
}
for peer in &mut peers {
    peer.try_advance().expect("全員の分がそろっている");
}
```

テストでは、届く順を入れ替えても 601 ティック毎回同じ状態になることを確かめています。実際の通信では、`Transport`(1行を送る・受ける)を自分で実装します。

### ずれを見つける

各参加者はティックごとに状態のハッシュを送り合います。わざと別のシードで始めた参加者は、ティック 1 でずれが検出されました(`desync()`)。

### 途中から加わる

状態に `Wire`(1行の文字列への書き出しと読み戻し)を実装すると、写し(`Snapshot`)を送れます。観戦者は 200 ティック目に写しを受け取って加わり、以後同じ状態で進みました。

```rust
let line = Message::snapshot(&peers[0].runtime().snapshot()).to_line();
let snapshot: Snapshot<Paint> = Message::from_line(&line).unwrap().into_snapshot().unwrap().unwrap();
let spectator = Lockstep::new(ValueRuntime::from_snapshot(snapshot), net, PlayerId(3), &all);
```

### 変わったところだけを描く

状態に `Diff` を実装し、ランタイムを `delta::Tracked` で包むと、ティックごとに変わったところだけを取り出せます。描画側の写し(`delta::Replica`)は差分だけで元と一致し続けました。毎ティック 192 マス全部を送る代わりに、変わったマスだけを送れます。

```rust
let deltas = peers[0].runtime_mut().drain_deltas(); // 状態を変えない操作なので runtime_mut で借りてよい
replica.apply_frame(peers[0].runtime().tick(), &deltas);
assert_eq!(replica.state(), peers[0].runtime().state());
```

## 約束ごと

- **自分の席だけを出す**: ルールはコマンドを出した参加者を知りません。p2 の参加者が `steer p1 down` を出すと、そのまま当たります。自分の席だけを出すのは参加者の側の約束です(今の通信は認証を扱いません)
- **伏せられない**: 全員が状態全体を持つので、隠れ情報は相手のプログラムから隠せません(第2回)
- **浮動小数を交換しない**: `Wire` は浮動小数に実装していません。交換する値は整数か固定小数点にします

## 画面

`tutorial-paint-view` は、同じプロセスの中で2人の参加者を `Loopback` でつなぎます。p1 のキーは p1 の参加者から、p2 のキーは p2 の参加者から出します。画面は p1 の参加者の状態を描き、2人の状態がそろっているかを HUD に出します。ルール・通信・画面の3層が、画面のコードでもそのまま分かれています。

## まとめ

- コマンドは意図だけを変え、動きはステップで同時に解決する。届いた順・席の番号で有利不利を出さない
- 公平さは、映して席を入れ替えるテストで確かめる
- 通信はロックステップ。送るのはコマンドだけ。ハッシュでずれを見つけ、写しで途中から加わり、差分で描画を軽くする

## 次へ

これで5回が終わりです。[3. 状態・コマンド・イベント](03-rules.md)からの章では、5回で使った書き方を、引けるように整理します。
