# 13. オンライン

[目次](README.md) / 前: [12. 表示とランタイム](12-runtime.md) / 次: [14. ルールの設計指針](14-design.md)

ルールが決定論なら、全員が同じ状態から同じコマンド列を同じステップに当てれば、全員が同じ状態になります。omochabox のオンラインはこの考え方(ロックステップ)だけで作っています。送るのはコマンドだけです。ルールのクレートは通信を知りません。

例は [第5回](02-5-paint.md) の陣取りです。

## 13.1 並び順の規則

同じステップのコマンドは、届いた順ではなく **(プレイヤー番号, 送信順) の昇順**で当てます。当てるのは、そのステップの `step` の前です(`sync::CommandQueue` / `PlayerCommand`)。届く順は通信の速さで人ごとに違うので、順番をコマンド自身で決めます。

それでも、ルールの側で「先に当てた人が有利」にならないように書きます。コマンドは意図だけを変え、結果はステップで同時に解決します([14.2](14-design.md#142-コマンドとステップのルールを分ける))。

## 13.2 ロックステップ

`net::Lockstep` は、全員の「このステップの分は出し終えた」(`end_turn`)とコマンドがそろうまで進めない、最小の通信です。

```rust
let mut peer = Lockstep::new(ValueRuntime::<Rules>::default(), transport, PlayerId(1), &players);

// 1ステップ分
peer.command(Command::Steer { seat: Seat::P1, dir: Dir::Up }); // 自分のコマンドを出す
peer.end_turn();                                                // このステップの分は出し終えた
peer.poll();                                                    // 届いたものを取り込む
if let Some(events) = peer.try_advance() {                      // 全員の分がそろっていれば進む
    // 描画など
}
```

通信路は `Transport`(1行を送る・受ける)を実装して渡します。ソケットなどは利用者が書きます。テストや見本では、同じプロセスの中でつなぐ `Loopback` を使います。

```rust
pub trait Transport {
    fn broadcast(&mut self, line: &str);   // ほかの全員へ1行を送る
    fn recv(&mut self) -> Option<String>;  // 届いている1行を取る(待たない)
}
```

## 13.3 ずれの検出と途中参加

### ずれを見つける

各参加者は、ステップごとに状態のハッシュ(`sync::state_hash`)を送り合います。食い違ったら `desync()` が最初にずれたステップを返します。決定論が崩れたとき(`HashMap` が紛れ込んだ・別の状態から始めた)にすぐ分かります。

### 途中から加わる

状態に `Wire`(1行の文字列への書き出しと読み戻し)を実装すると、写し(`Snapshot`)を送れます。加わる人は写しから始め、以後は同じコマンド列を当てます。

```rust
let line = Message::snapshot(&peer.runtime().snapshot()).to_line();
// …送る…
let snapshot: Snapshot<Paint> = Message::from_line(&line).unwrap().into_snapshot().unwrap().unwrap();
let newcomer = Lockstep::new(ValueRuntime::from_snapshot(snapshot), net, PlayerId(3), &all);
```

`Wire` は型ごとに手で書きます(数・文字列・`BTreeMap`・配列・`Rng` には実装があります。`derive(Arg)` の型は台本の表記で書けます)。`decode(encode(x)) == x` をテストで確かめます。

## 13.4 差分だけを送る

描画の側(観戦用の画面など)に毎ステップ状態全体を送ると重いときは、差分を送ります。状態に `Diff` を実装し、ランタイムを `delta::Tracked` で包むと、ステップごとの差分を取り出せます。受け取る側は `delta::Replica` に当てて写しを進めます。

```rust
pub trait Diff: Sized {
    type Delta: Clone + fmt::Debug;
    fn diff(old: &Self, new: &Self) -> Option<Self::Delta>; // 変わっていなければ None
    fn apply(&mut self, delta: &Self::Delta);
}
```

```rust
let deltas = peer.runtime_mut().drain_deltas(); // 状態を変えない操作なので runtime_mut で借りてよい
replica.apply_frame(peer.runtime().tick(), &deltas);
assert_eq!(replica.state(), peer.runtime().state());
```

`apply(old, diff(old, new)) == new` をテストで確かめます。差分に入れ忘れた項目(第5回では乱数)は、写しと元が食い違ってすぐ分かります。

## 13.5 交換する値に浮動小数を使わない

`Wire` は浮動小数に実装していません。環境によって計算結果がわずかに違いうるので、通信で交換する値(状態・コマンドの引数)は整数か固定小数点にします。ルールで浮動小数を使わない([7. 決定論](07-determinism.md))のと同じ理由です。

## 13.6 遅れて届いたコマンドを巻き戻して取り込む

ロックステップは全員の分がそろうまで待ちます。待たずに進め、遅れて届いたコマンドを後から取り込むなら `sync::Rollback` を使います(格闘ゲームのロールバックと同じ考え方)。

```rust
let mut rb = Rollback::<Rules>::new(Match::default(), 8); // 8 ティックまでさかのぼれる
rb.submit(PlayerCommand::new(rb.tick(), me, 0, local))?;  // 手元の入力
rb.submit(PlayerCommand::new(late_tick, other, 0, remote))?; // 遅れて届いた入力(過去のティック)
let events = rb.advance(); // 必要ならやり直してから、今のティックを1つ進める
```

- 直近 `window` ティックの始まりの写しを持ち、過去のティックのコマンドが届くと、次の `advance` でそのティックの写しからやり直します。結果は最初から全部のコマンドで進めた状態と一致します(決定論のため)
- 届くまでは、そのコマンドは「なかった」ものとして進めます。押しっぱなしの入力を状態に持つゲームなら、これがそのまま「前の入力のまま」の予測になります
- `advance` が返すのは今のティックのイベントだけです。やり直した区間のイベントは返さないので、画面はやり直した後の状態から作り直します(`last_rollback` でやり直したかが分かります)
- `window` より古いコマンドは `TooLate` で拒否します。`snapshot_at(t)` の写しのうち、もう遅れたコマンドが届かないティックのものは確定した状態なので、`state_hash` を交換してずれを確かめられます

## 13.7 見え方だけを送る

隠れ情報のあるゲームを、相手のプログラムからも隠して遊ぶには、正本の状態をホストだけが持ちます。ルール集合に `Observe`([6.6](06-visibility.md#66-遊び手は自分の見え方だけを読む))を実装すると、`net::Host` が参加者ごとに**その役割から見た状態と、その役割に見えたイベント**だけを送ります。

```rust
let mut host = Host::<Rules>::new(Duel::default());
let p1 = host.join(Role::Seat(Seat::P1));            // 参加者を役割つきで迎える
host.command(Command::Start { seed });                // 開始などはホストが出す
host.receive(p1, &line)?;                             // 届いた1行。ほかの席のコマンドは NotAllowed
host.apply();                                         // ターン制: 受け取った順に当てる(ティック制なら step)
for (client, update) in host.flush() {                // 参加者ごとの Update { tick, view, events }
    send(client, update.to_line());                   // View と Event が Wire なら1行になる
}

let mut me = Client::<Rules>::new(Role::Seat(Seat::P2));
me.apply(Update::from_line(&line)?);                  // 状態全体は持たない
let v = me.view();                                    // 画面・遊び手はこれを見る
```

- 届いたコマンドは `Observe::may_issue` で確かめます。自分の席のコマンドしか出せないので、送り手の照合がホストでできます
- 見え方が変わらず、見えたイベントもない参加者には送りません
- 通信路(ソケットなど)と認証(名乗った役割が本当か)は扱いません

## 13.8 できないこと

| できないこと | どうするか |
|---|---|
| 入力遅延・欠落の再送 | 持っていません。全員の分がそろうまで待ちます(個人開発の小さな対戦向けの最小) |
| 届くのが遅れたコマンド | `Lockstep` は拒否します(勝手に巻き戻しません)。待たずに進めるなら `sync::Rollback`(13.6) |
| 隠れ情報の秘匿 | `Lockstep` ではできません(全員が状態全体を持つ)。隠すなら `net::Host`(13.7) |
| 送り手の照合 | `Lockstep` では、自分の席だけを出すのは参加者の側の約束です。`net::Host` は `Observe::may_issue` で確かめます(認証は扱いません) |

## やりたいこと別の見本

- ロックステップ: `examples/tips/lockstep`
- 並び順の規則: `examples/tips/command-queue`
- 差分: `examples/tips/grid-delta`
- 写しと再生・巻き戻し: `examples/tips/replay-snapshot`

## 次へ

[14. ルールの設計指針](14-design.md)では、ここまでの書き方を選ぶときの指針をまとめます。
