use omochabox::Wire;
use omochabox_runtime::net::{Lockstep, Loopback, Message, NetIssue, Transport};
use omochabox_runtime::sync::{PlayerId, Snapshot};
use omochabox_runtime::testing::Rng;
use omochabox_runtime::{Runtime, ValueRuntime};
use rope::rules::{Command, Rules};
use rope::Rope;

type Peer = Lockstep<Rules, ValueRuntime<Rules>, Loopback>;

fn ids(n: u32) -> Vec<PlayerId> {
    (1..=n).map(PlayerId).collect()
}

fn random_command(rng: &mut Rng) -> Command {
    if rng.chance(1, 3) {
        Command::Surge
    } else {
        Command::Pull {
            by: rng.range(-3, 3) as i32,
        }
    }
}

fn group(n: u32) -> Vec<Peer> {
    Loopback::group(n as usize)
        .into_iter()
        .zip(ids(n))
        .map(|(net, me)| Lockstep::new(ValueRuntime::default(), net, me, &ids(n)))
        .collect()
}

/// 1ティック: 全員がコマンドを出して `end_turn` → 届いたものを取り込む → 全員が進める。
/// `shuffle` が真なら、届いた順を入れ替えてから取り込む。
fn round(peers: &mut [Peer], rng: &mut Rng, shuffle: bool) -> Vec<NetIssue> {
    for peer in peers.iter_mut() {
        for _ in 0..rng.below(3) {
            peer.command(random_command(rng));
        }
        peer.end_turn();
    }
    let mut issues = Vec::new();
    for peer in peers.iter_mut() {
        if shuffle {
            peer.transport_mut().reverse_inbox();
        }
        issues.extend(peer.poll());
    }
    for peer in peers.iter_mut() {
        peer.try_advance().expect("全員の分が揃っている");
    }
    // 進めたあとのハッシュを取り込む
    for peer in peers.iter_mut() {
        issues.extend(peer.poll());
    }
    issues
}

#[test]
fn 三人が同じコマンド列で同じ状態に進む() {
    let mut rng = Rng::new(1);
    let mut peers = group(3);
    for tick in 0..50 {
        let issues = round(&mut peers, &mut rng, false);
        assert!(issues.is_empty(), "{issues:?}");
        let first = peers[0].runtime().state();
        for p in &peers[1..] {
            assert_eq!(p.runtime().state(), first, "tick {tick}");
        }
    }
    assert!(peers.iter().all(|p| p.desync().is_none()));
}

#[test]
fn 届く順が入れ替わっても同じ状態に進む() {
    let run = |shuffle: bool| {
        let mut rng = Rng::new(7);
        let mut peers = group(3);
        for _ in 0..50 {
            round(&mut peers, &mut rng, shuffle);
        }
        *peers[0].runtime().state()
    };
    assert_eq!(run(false), run(true));
}

#[test]
fn 全員が揃うまでは進まない() {
    let mut peers = group(2);
    peers[0].command(Command::Pull { by: 1 });
    peers[0].end_turn();
    peers[1].poll();
    // 相手がまだ end_turn していない
    assert!(peers[1].try_advance().is_none());
    assert!(peers[0].try_advance().is_none());
    peers[1].end_turn();
    peers[0].poll();
    assert!(peers[0].try_advance().is_some());
    assert!(peers[1].try_advance().is_some());
    assert_eq!(peers[0].runtime().state(), peers[1].runtime().state());
}

#[test]
fn 状態がずれた参加者は最初にずれたティックで検出される() {
    let mut rng = Rng::new(3);
    let mut nets = Loopback::group(2);
    let second = nets.remove(1);
    let mut peers: Vec<Peer> = vec![
        Lockstep::new(
            ValueRuntime::default(),
            nets.remove(0),
            PlayerId(1),
            &ids(2),
        ),
        // 片方だけ、知らせずに初期状態を変えておく
        Lockstep::new(
            ValueRuntime::from_state(Rope { pos: 100 }),
            second,
            PlayerId(2),
            &ids(2),
        ),
    ];
    for _ in 0..5 {
        round(&mut peers, &mut rng, false);
    }
    assert_eq!(peers[0].desync(), Some(1));
    assert_eq!(peers[1].desync(), Some(1));
}

#[test]
fn 壊れた行と知らないプレイヤーは問題として返し通信は続く() {
    let mut nets = Loopback::group(3);
    let mut peer = Lockstep::<Rules, _, _>::new(
        ValueRuntime::default(),
        nets.remove(0),
        PlayerId(1),
        &ids(2),
    );
    let mut other = nets.remove(0);
    other.broadcast("これは壊れた行 \"");
    other.broadcast(
        &Message::Command {
            tick: 0,
            player: PlayerId(2),
            seq: 0,
            line: "fly".into(),
        }
        .to_line(),
    );
    other.broadcast(
        &Message::Done {
            tick: 0,
            player: PlayerId(9),
            count: 0,
        }
        .to_line(),
    );
    let issues = peer.poll();
    assert_eq!(issues.len(), 3, "{issues:?}");
    assert!(matches!(issues[0], NetIssue::BadMessage(_)));
    assert!(matches!(issues[1], NetIssue::BadCommand(_)));
    assert!(matches!(issues[2], NetIssue::UnknownPlayer(PlayerId(9))));
}

#[test]
fn 途中参加は写しを受け取って続きから同じ状態に進む() {
    let mut rng = Rng::new(11);
    let mut peers = group(2);
    for _ in 0..30 {
        round(&mut peers, &mut rng, false);
    }
    // 既存の1人が写しを1行にして送る。参加者は読み戻して、その時点から始める
    let line = Message::snapshot(&peers[0].runtime().snapshot()).to_line();
    let snapshot: Snapshot<Rope> = Message::from_line(&line)
        .unwrap()
        .into_snapshot()
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.tick, 30);

    let joiner_net = peers[0].transport_mut().join();
    for p in peers.iter_mut() {
        p.add_player(PlayerId(3));
    }
    peers.push(Lockstep::new(
        ValueRuntime::from_snapshot(snapshot),
        joiner_net,
        PlayerId(3),
        &ids(3),
    ));
    for tick in 30..60 {
        let issues = round(&mut peers, &mut rng, false);
        assert!(issues.is_empty(), "{issues:?}");
        let first = peers[0].runtime().state();
        assert!(
            peers.iter().all(|p| p.runtime().state() == first),
            "tick {tick}"
        );
    }
    assert!(peers.iter().all(|p| p.desync().is_none()));
}
