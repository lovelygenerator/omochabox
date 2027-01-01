use battle::rules::{Command, Rules};
use battle::{Battle, Event, Unit, UnitId};
use omochabox_runtime::testing::Fuzz;
use omochabox_runtime::{Runtime, ValueRuntime};

fn unit(id: u32, hp: u32, atk: u32) -> Unit {
    Unit {
        id: UnitId(id),
        hp,
        atk,
    }
}

#[test]
fn 個体のルールは個体だけでテストできる() {
    assert_eq!(unit(1, 10, 2).take_damage(3).hp, 7);
    assert_eq!(unit(1, 2, 2).take_damage(9).hp, 0);
    assert!(unit(1, 2, 2).take_damage(2).is_down());
}

#[test]
fn だれを狙うかは集約が決める_最も弱い相手で同じなら小さいid() {
    let mut rt = ValueRuntime::<Rules>::default();
    for (hp, atk) in [(9, 1), (4, 1), (4, 1), (7, 1)] {
        rt.command(Command::Spawn { hp, atk });
    }
    let battle: &Battle = rt.state();
    assert_eq!(battle.target_of(UnitId(1)), Some(UnitId(2)));
    // 自分は狙わない: u2 から見て最弱は(自分を除いた)u3
    assert_eq!(battle.target_of(UnitId(2)), Some(UnitId(3)));
}

#[test]
fn 同時に殴り合うので_相打ちになりうる() {
    let mut rt = ValueRuntime::<Rules>::default();
    rt.command(Command::Spawn { hp: 3, atk: 3 });
    rt.command(Command::Spawn { hp: 3, atk: 3 });
    let events = rt.step();
    // 逐次に処理すると片方が倒れて殴り返せないが、同時解決なので両方が殴り、両方が倒れる
    assert_eq!(
        events,
        vec![
            Event::Struck {
                from: UnitId(1),
                to: UnitId(2),
                damage: 3
            },
            Event::Struck {
                from: UnitId(2),
                to: UnitId(1),
                damage: 3
            },
            Event::Fell { id: UnitId(1) },
            Event::Fell { id: UnitId(2) },
        ]
    );
    assert!(rt.state().units().is_empty());
}

#[test]
fn 判断はステップ開始時点の状態で決まる() {
    // u1(体力3) と u2(体力3) と u3(体力9)。u1・u2 は互いを狙う(最弱の相手)、u3 は u1 を狙う(id が小さい)
    let mut rt = ValueRuntime::<Rules>::default();
    for (hp, atk) in [(3, 1), (3, 1), (9, 1)] {
        rt.command(Command::Spawn { hp, atk });
    }
    rt.step();
    // u1 は u2 と u3 から 1+1、u2 は u1 から 1 …… 開始時点の判断どおり
    assert_eq!(
        rt.state().units(),
        &[unit(1, 1, 1), unit(2, 2, 1), unit(3, 9, 1)]
    );
}

/// 不変条件: 体力は増えない / 倒れた個体は残らない / id は昇順で重複しない。
fn check(before: &Battle, after: &Battle, events: &[Event]) -> Result<(), String> {
    if after.units().iter().any(|u| u.is_down()) {
        return Err("倒れた個体が残っている".into());
    }
    if after.units().windows(2).any(|w| w[0].id >= w[1].id) {
        return Err("id が昇順でない".into());
    }
    for u in after.units() {
        if let Some(b) = before.units().iter().find(|b| b.id == u.id) {
            if u.hp > b.hp {
                return Err(format!("{:?} の体力が増えた", u.id));
            }
        }
    }
    let fell = events
        .iter()
        .filter(|e| matches!(e, Event::Fell { .. }))
        .count();
    let joined = events
        .iter()
        .filter(|e| matches!(e, Event::Joined { .. }))
        .count();
    if before.units().len() + joined != after.units().len() + fell {
        return Err("人数とイベントが合わない".into());
    }
    Ok(())
}

#[test]
fn ランダムな操作列でも不変条件が守られる() {
    Fuzz::<Rules>::new()
        .seeds(1..=100)
        .steps(80)
        .command_chance(1, 3)
        .command(|rng, _| Command::Spawn {
            hp: rng.range(1, 12) as u32,
            atk: rng.range(1, 4) as u32,
        })
        .check(check)
        .run();
}
