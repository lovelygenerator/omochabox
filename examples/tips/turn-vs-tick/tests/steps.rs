use omochabox_runtime::{Runtime, ValueRuntime};
use turret::rules::{Command, Rules};
use turret::{Event, COOLDOWN};

#[test]
fn ターン制_コマンドがその場で結果を決め_待ち時間はターン数で数える() {
    let mut rt = ValueRuntime::<Rules>::default();
    assert_eq!(rt.command(Command::Fire), vec![Event::Fired { shots: 1 }]);
    // 同じターンにもう一度撃とうとしても撃てない
    assert_eq!(
        rt.command(Command::Fire),
        vec![Event::NotReady { left: COOLDOWN }]
    );
    // 1ターン = 1ステップ。待ち時間ぶんターンを終えると撃てる
    for _ in 0..COOLDOWN - 1 {
        assert!(rt.step().is_empty());
    }
    assert_eq!(rt.step(), vec![Event::Ready]);
    assert_eq!(rt.command(Command::Fire), vec![Event::Fired { shots: 2 }]);
}

#[test]
fn ティック制_引き金を引き続けると一定の間隔で撃ち続ける() {
    let mut rt = ValueRuntime::<Rules>::default();
    // コマンドは意図を書くだけで、イベントは出ない
    assert!(rt.command(Command::HoldTrigger { on: true }).is_empty());
    let mut fired_at = Vec::new();
    for _ in 0..12 {
        let events = rt.step();
        if events.iter().any(|e| matches!(e, Event::Fired { .. })) {
            fired_at.push(rt.tick());
        }
    }
    // 1ティック目に撃ち、そのあと COOLDOWN ティックごと(待ち時間が明けたステップに続けて撃つ)。
    // 間隔はルールが決め、コマンドを出したタイミングには依らない
    let gap = u64::from(COOLDOWN);
    assert_eq!(fired_at, vec![1, 1 + gap, 1 + 2 * gap, 1 + 3 * gap]);
}

#[test]
fn ティック制_引き金を離すと撃たない() {
    let mut rt = ValueRuntime::<Rules>::default();
    rt.command(Command::HoldTrigger { on: true });
    rt.step();
    rt.command(Command::HoldTrigger { on: false });
    for _ in 0..20 {
        rt.step();
    }
    assert_eq!(rt.state().shots, 1);
}

#[test]
fn ルールはステップの実時間を知らない_毎秒30ティックなら待ち時間は0_1秒() {
    // 実時間との対応は外周の約束。ここでは例として計算するだけ。
    let hz = 30;
    let millis = u64::from(COOLDOWN) * 1000 / hz;
    assert_eq!(millis, 100);
}
