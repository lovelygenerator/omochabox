//! 通信で2人の状態を揃える(SPEC 1.1): ロックステップ・届く順・ずれの検出・途中参加・差分。
//! ルールのクレートは通信を知らない。通信は runtime の `Lockstep` と `Loopback`(同じプロセスの中の通信路)。

mod common;

use common::Painter;
use omochabox::{RuleSet, Wire};
use omochabox_runtime::delta::{Replica, Tracked};
use omochabox_runtime::net::{Lockstep, Loopback, Message};
use omochabox_runtime::sync::{PlayerId, Snapshot};
use omochabox_runtime::testing::Rng;
use omochabox_runtime::{Runtime, ValueRuntime};
use tutorial_paint::paint::rules::{Command, Rules};
use tutorial_paint::paint::{Dir, Paint, Phase, Seat};

type Peer<B> = Lockstep<Rules, B, Loopback>;

fn ids() -> Vec<PlayerId> {
    vec![PlayerId(1), PlayerId(2)]
}

/// 2人の参加者(p1・p2)。
fn pair() -> Vec<Peer<ValueRuntime<Rules>>> {
    Loopback::group(2)
        .into_iter()
        .zip(ids())
        .map(|(net, me)| Lockstep::new(ValueRuntime::default(), net, me, &ids()))
        .collect()
}

/// 1ティック: 各参加者が自分の遊び手のコマンドを出して `end_turn` → 取り込む → 全員が進める → ハッシュを取り込む。
/// `bots[i]` は参加者 i の遊び手(`None` は観戦者で、何も出さない)。
fn round<B: Runtime<Rules>>(
    peers: &mut [Peer<B>],
    bots: &mut [Option<Painter>],
    rng: &mut Rng,
    shuffle: bool,
) {
    for (peer, bot) in peers.iter_mut().zip(bots.iter_mut()) {
        let state = peer.runtime().state().clone();
        if state.phase == Phase::Ready && bot.as_ref().is_some_and(|b| b.seat == Seat::P1) {
            peer.command(Command::Start { seed: 7 });
        }
        if let Some(c) = bot.as_mut().and_then(|b| b.decide(rng, &state)) {
            peer.command(c);
        }
        peer.end_turn();
    }
    for peer in peers.iter_mut() {
        if shuffle {
            peer.transport_mut().reverse_inbox();
        }
        assert!(peer.poll().is_empty());
    }
    for peer in peers.iter_mut() {
        peer.try_advance().expect("全員の分が揃っている");
    }
    for peer in peers.iter_mut() {
        assert!(peer.poll().is_empty());
    }
}

fn bots() -> Vec<Option<Painter>> {
    vec![Some(Painter::new(Seat::P1)), Some(Painter::new(Seat::P2))]
}

#[test]
fn 二人が自分の席だけを操作して毎ティック同じ状態に進む() {
    for shuffle in [false, true] {
        let mut peers = pair();
        let mut bots = bots();
        // 遊び手の乱数は参加者ごとに別でよい(送るのはコマンドだけ)
        let mut rng = Rng::new(1);
        for tick in 0..=601 {
            round(&mut peers, &mut bots, &mut rng, shuffle);
            assert_eq!(
                peers[0].runtime().state(),
                peers[1].runtime().state(),
                "tick {tick}"
            );
        }
        assert_eq!(peers[0].runtime().state().phase, Phase::Finished);
        assert!(peers.iter().all(|p| p.desync().is_none()));
    }
}

#[test]
fn 状態が食い違った参加者は最初にずれたティックで検出される() {
    let mut nets = Loopback::group(2);
    let second = nets.remove(1);
    let mut peers = vec![
        Lockstep::new(ValueRuntime::default(), nets.remove(0), PlayerId(1), &ids()),
        // p2 だけ、知らせずに別のシードで始めた状態から入る
        Lockstep::new(
            ValueRuntime::from_state(Paint::new(99)),
            second,
            PlayerId(2),
            &ids(),
        ),
    ];
    let mut bots = bots();
    let mut rng = Rng::new(1);
    for _ in 0..5 {
        round(&mut peers, &mut bots, &mut rng, false);
    }
    assert_eq!(peers[0].desync(), Some(1));
    assert_eq!(peers[1].desync(), Some(1));
}

#[test]
fn 観戦者は対戦の途中から写しで加わり同じ状態で進む() {
    let mut peers = pair();
    let mut bots = bots();
    let mut rng = Rng::new(3);
    for _ in 0..200 {
        round(&mut peers, &mut bots, &mut rng, false);
    }
    // p1 が写しを1行にして送り、観戦者が読み戻して、その時点から始める
    let line = Message::snapshot(&peers[0].runtime().snapshot()).to_line();
    let snapshot: Snapshot<Paint> = Message::from_line(&line)
        .unwrap()
        .into_snapshot()
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.tick, 200);
    let net = peers[0].transport_mut().join();
    for p in peers.iter_mut() {
        p.add_player(PlayerId(3));
    }
    peers.push(Lockstep::new(
        ValueRuntime::from_snapshot(snapshot),
        net,
        PlayerId(3),
        &[PlayerId(1), PlayerId(2), PlayerId(3)],
    ));
    bots.push(None);
    for tick in 200..=601 {
        round(&mut peers, &mut bots, &mut rng, true);
        let first = peers[0].runtime().state();
        assert!(
            peers.iter().all(|p| p.runtime().state() == first),
            "tick {tick}"
        );
    }
    assert!(peers.iter().all(|p| p.desync().is_none()));
}

#[test]
fn 写しは1行の文字列で往復する() {
    let mut s = Paint::new(5);
    for _ in 0..100 {
        s = Rules::step(Rules::handle(s, Command::Dash { seat: Seat::P2 }).state).state;
    }
    let back = Paint::from_line(&s.to_line()).unwrap();
    assert_eq!(back, s);
}

#[test]
fn 差分だけで描画側の写しが元と一致し続ける() {
    // 参加者のランタイムを `delta::Tracked` で包み、ティックごとに差分を取り出して写しへ送る
    let mut peers: Vec<Peer<Tracked<Rules, ValueRuntime<Rules>>>> = Loopback::group(2)
        .into_iter()
        .zip(ids())
        .map(|(net, me)| Lockstep::new(Tracked::new(ValueRuntime::default()), net, me, &ids()))
        .collect();
    let mut replica = Replica::new(Paint::default(), 0);
    let mut bots = bots();
    let mut rng = Rng::new(5);
    let mut cells_sent = 0;
    for _ in 0..=601 {
        round(&mut peers, &mut bots, &mut rng, false);
        // 差分を取り出すのは状態を変えない操作なので、`runtime_mut` で借りてよい
        let deltas = peers[0].runtime_mut().drain_deltas();
        cells_sent += deltas.iter().map(|d| d.cells.len()).sum::<usize>();
        replica.apply_frame(peers[0].runtime().tick(), &deltas);
        assert_eq!(replica.state(), peers[0].runtime().state());
        // もう1人の差分も取り出しておく(溜めない)
        peers[1].runtime_mut().drain_deltas();
    }
    // 毎ティック全部(192 マス)を送る代わりに、変わったマスだけを送った
    assert!(cells_sent < 192 * 10, "{cells_sent}");
}

/// ルールはコマンドを出した参加者を知らないので、p2 の参加者が p1 の席のコマンドを出すと当たる。
#[test]
fn ルールは送り手を知らないので相手の席のコマンドも当たる() {
    let mut peers = pair();
    peers[0].command(Command::Start { seed: 1 });
    for p in peers.iter_mut() {
        p.end_turn();
    }
    for p in peers.iter_mut() {
        p.poll();
    }
    for p in peers.iter_mut() {
        p.try_advance().unwrap();
    }
    // p2 の参加者が、p1 の筆の向きを変える
    peers[1].command(Command::Steer {
        seat: Seat::P1,
        dir: Dir::Down,
    });
    for p in peers.iter_mut() {
        p.end_turn();
    }
    for p in peers.iter_mut() {
        p.poll();
    }
    for p in peers.iter_mut() {
        p.try_advance().unwrap();
    }
    assert_eq!(
        peers[0].runtime().state().brush(Seat::P1).next_dir,
        Dir::Down
    );
}
