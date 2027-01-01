//! オンライン対応の土台(`omochabox_runtime::sync`)の仕様。爆弾の `light` は先に着いたほうだけが効くので、並び順の確認に使える。

use bomb::rules::{Command, Rules};
use bomb::Bomb;
use omochabox_runtime::runtime::{replay, Recorded, Runtime, ValueRuntime};
use omochabox_runtime::sync::*;

fn pc(tick: u64, player: u32, seq: u32, fuse: u32) -> PlayerCommand<Command> {
    PlayerCommand::new(tick, PlayerId(player), seq, Command::Light { fuse })
}

fn run(order: &[usize]) -> Bomb {
    let cmds = [pc(1, 2, 0, 9), pc(1, 1, 0, 5), pc(1, 1, 1, 7)];
    let mut rt = ValueRuntime::<Rules>::default();
    let mut q = CommandQueue::<Rules>::new();
    for &i in order {
        q.submit(rt.tick(), cmds[i].clone()).unwrap();
    }
    for _ in 0..3 {
        q.advance(&mut rt);
    }
    *rt.state()
}

#[test]
fn 同じティックのコマンドは届いた順によらずプレイヤー番号と送信順で適用される() {
    let a = run(&[0, 1, 2]);
    assert_eq!(a, run(&[2, 1, 0]));
    assert_eq!(a, run(&[1, 0, 2]));
    // プレイヤー1の最初のコマンド(fuse 5)が勝つ。ティック1で点火→step で4→次の step で3。
    assert_eq!(a.fuse, Some(3));
}

#[test]
fn 遅れて届いたコマンドと重複は受け付けない() {
    let mut q = CommandQueue::<Rules>::new();
    assert_eq!(
        q.submit(3, pc(2, 1, 0, 5)),
        Err(RejectReason::TooLate { tick: 2, now: 3 })
    );
    q.submit(3, pc(3, 1, 0, 5)).unwrap();
    assert_eq!(q.submit(3, pc(3, 1, 0, 6)), Err(RejectReason::Duplicate));
    assert_eq!(q.len(), 1);
}

#[test]
fn 先のティックのコマンドはそのティックまで待つ() {
    let mut rt = ValueRuntime::<Rules>::default();
    let mut q = CommandQueue::<Rules>::new();
    q.submit(0, pc(2, 1, 0, 5)).unwrap();
    q.advance(&mut rt);
    q.advance(&mut rt);
    assert_eq!(rt.state().fuse, None);
    q.advance(&mut rt);
    assert_eq!(rt.state().fuse, Some(4));
    assert!(q.is_empty());
}

#[test]
fn 状態ハッシュは同じ状態で一致し_違う状態でずれる() {
    let mut a = ValueRuntime::<Rules>::default();
    let mut b = ValueRuntime::<Rules>::default();
    a.command(Command::Light { fuse: 5 });
    b.command(Command::Light { fuse: 5 });
    assert_eq!(state_hash(a.state()), state_hash(b.state()));
    // 値を固定して、版やプラットフォームで変わらないことを確かめる。
    assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);

    let (mut ha, mut hb) = (Vec::new(), Vec::new());
    for t in 0..4u64 {
        if t == 2 {
            b.command(Command::Light { fuse: 1 }); // 効かないが Ignored が出るだけ → 状態は同じ
        }
        a.step();
        b.step();
        ha.push((t, state_hash(a.state())));
        hb.push((t, state_hash(b.state())));
    }
    assert_eq!(first_desync(&ha, &hb), None);
    hb[3].1 ^= 1;
    assert_eq!(first_desync(&ha, &hb), Some(3));
}

#[test]
fn スナップショットから再開しコマンド列を再生すると最初から流した結果と一致する() {
    let mut rec = Recorded::<Rules, _>::new(ValueRuntime::<Rules>::default());
    let mut snap = None;
    for t in 0..8u64 {
        if t == 1 {
            rec.command(Command::Light { fuse: 6 });
        }
        if t == 3 {
            snap = Some(ValueRuntime::<Rules>::from_snapshot(Snapshot::new(
                rec.tick(),
                *rec.state(),
            )));
        }
        rec.step();
    }
    let from_start = replay::<Rules, _>(rec.log(), ValueRuntime::default(), 8);
    let from_snap = replay::<Rules, _>(rec.log(), snap.unwrap(), 8);
    assert_eq!(from_start.state(), rec.state());
    assert_eq!(from_snap.state(), rec.state());
    assert_eq!(from_snap.tick(), 8);
}

#[test]
fn スナップショットの取得と復元() {
    let mut rt = ValueRuntime::<Rules>::default();
    rt.command(Command::Light { fuse: 4 });
    rt.step();
    let snap = rt.snapshot();
    rt.step();
    rt.step();
    let restored = ValueRuntime::<Rules>::from_snapshot(snap.clone());
    assert_eq!(restored.tick(), 1);
    assert_eq!(restored.state().fuse, Some(3));
    assert_eq!(snap.hash(), state_hash(restored.state()));
}
