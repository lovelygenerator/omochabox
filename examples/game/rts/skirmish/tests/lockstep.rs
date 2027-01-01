//! ロックステップ通信(`omochabox_runtime::net`)の検証。同じプロセス内の通信路(`Loopback`)で、
//! 複数人が同じ状態に進むこと、到着順の入れ替わり、ずれの検出、途中参加を確かめる。

use game_rts_skirmish::skirmish::rules::{Command, Rules};
mod common;

use common::random;
use game_rts_skirmish::skirmish::{Battlefield, Kind, Team, UnitId};
use omochabox::RuleSet;
use omochabox::Wire;
use omochabox_runtime::net::{Lockstep, Loopback, Message, NetIssue};
use omochabox_runtime::sync::{PlayerId, Snapshot};
use omochabox_runtime::testing::Rng;
use omochabox_runtime::{Runtime, ValueRuntime};

type Peer = Lockstep<Rules, ValueRuntime<Rules>, Loopback>;

fn ids(n: u32) -> Vec<PlayerId> {
    (1..=n).map(PlayerId).collect()
}

fn group(n: u32) -> Vec<Peer> {
    Loopback::group(n as usize)
        .into_iter()
        .zip(ids(n))
        .map(|(net, me)| Lockstep::new(ValueRuntime::default(), net, me, &ids(n)))
        .collect()
}

/// 全員が今のティックのコマンドを出して `end_turn` し、全員が1ステップ進める。
/// `shuffle` が真なら、届いた順を入れ替えてから取り込む。
fn round(peers: &mut [Peer], rng: &mut Rng, shuffle: bool) -> Vec<NetIssue> {
    for peer in peers.iter_mut() {
        for _ in 0..rng.below(3) {
            let command = random(rng, peer.runtime().state());
            peer.command(command);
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
    // 進めた後のハッシュを取り込む
    for peer in peers.iter_mut() {
        issues.extend(peer.poll());
    }
    issues
}

#[test]
fn 三人が同じコマンド列で同じ状態に進む() {
    for seed in 0..10 {
        let mut rng = Rng::new(seed);
        let mut peers = group(3);
        for tick in 0..60 {
            let issues = round(&mut peers, &mut rng, false);
            assert!(issues.is_empty(), "{issues:?}");
            let first = peers[0].runtime().state();
            for p in &peers[1..] {
                assert_eq!(p.runtime().state(), first, "seed {seed} tick {tick}");
            }
        }
        assert!(peers.iter().all(|p| p.desync().is_none()));
        assert!(!peers[0].runtime().state().units().is_empty());
    }
}

#[test]
fn 届く順が入れ替わっても同じ状態に進む() {
    // 入れ替えなし(別の乱数でなく同じ操作)と、入れ替えありの結果が一致する
    let run = |shuffle: bool| {
        let mut rng = Rng::new(42);
        let mut peers = group(3);
        for _ in 0..60 {
            round(&mut peers, &mut rng, shuffle);
        }
        assert!(peers.iter().all(|p| p.desync().is_none()));
        peers[0].runtime().state().clone()
    };
    assert_eq!(run(false), run(true));
}

#[test]
fn 全員が揃うまでは進まない() {
    let mut peers = group(2);
    peers[0].command(Command::Spawn {
        team: Team::Red,
        kind: Kind::Infantry,
        x: 1,
        y: 1,
    });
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
    // 出した後は同じティックにコマンドを足せない(次のティックなら出せる)
    assert!(peers[0].command(Command::Stop {
        team: Team::Red,
        unit: UnitId(1)
    }));
}

#[test]
fn コマンドを出し終えたティックには足せない() {
    let mut peers = group(2);
    peers[0].end_turn();
    assert!(!peers[0].command(Command::Spawn {
        team: Team::Red,
        kind: Kind::Infantry,
        x: 1,
        y: 1,
    }));
}

#[test]
fn 状態がずれた参加者は最初にずれたティックで検出される() {
    let mut rng = Rng::new(3);
    let mut nets = Loopback::group(2);
    // 片方だけ、他に知らせずに初期状態を変えておく(ユニットが1体多い)
    let extra = Rules::handle(
        Battlefield::default(),
        Command::Spawn {
            team: Team::Red,
            kind: Kind::Infantry,
            x: 1,
            y: 1,
        },
    )
    .state;
    let second = nets.remove(1);
    let mut peers: Vec<Peer> = vec![
        Lockstep::new(
            ValueRuntime::default(),
            nets.remove(0),
            PlayerId(1),
            &ids(2),
        ),
        Lockstep::new(
            ValueRuntime::from_state(extra),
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
        ValueRuntime::<Rules>::default(),
        nets.remove(0),
        PlayerId(1),
        &ids(2),
    );
    let mut other = nets.remove(0);
    use omochabox_runtime::net::Transport;
    other.broadcast("これは壊れた行 \"");
    other.broadcast(
        &Message::Command {
            tick: 0,
            player: PlayerId(2),
            seq: 0,
            line: "fly u1".into(),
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
    assert!(matches!(issues[0], NetIssue::BadMessage(_)), "{issues:?}");
    assert!(matches!(issues[1], NetIssue::BadCommand(_)), "{issues:?}");
    assert_eq!(issues[2], NetIssue::UnknownPlayer(PlayerId(9)));
}

#[test]
fn 途中参加は写しを受け取って続きから同じ状態に進む() {
    let mut rng = Rng::new(11);
    let mut peers = group(2);
    for _ in 0..40 {
        round(&mut peers, &mut rng, false);
    }
    // 既存の1人が写しを送る。参加者は受け取って、その時点から始める
    let snapshot_line = Message::snapshot(&peers[0].runtime().snapshot()).to_line();
    let message = Message::from_line(&snapshot_line).unwrap();
    let snapshot: Snapshot<Battlefield> = message.into_snapshot().unwrap().unwrap();
    assert_eq!(snapshot.tick, 40);
    assert_eq!(&snapshot.state, peers[0].runtime().state());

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
    for tick in 40..80 {
        let issues = round(&mut peers, &mut rng, false);
        assert!(issues.is_empty(), "{issues:?}");
        let first = peers[0].runtime().state();
        assert!(
            peers[1..].iter().all(|p| p.runtime().state() == first),
            "tick {tick}"
        );
    }
    assert!(peers.iter().all(|p| p.desync().is_none()));
}

#[test]
fn 状態は文字列で往復する() {
    let mut rng = Rng::new(5);
    let mut peers = group(2);
    for _ in 0..30 {
        round(&mut peers, &mut rng, false);
    }
    let state = peers[0].runtime().state();
    assert_eq!(&Battlefield::from_line(&state.to_line()).unwrap(), state);
}
