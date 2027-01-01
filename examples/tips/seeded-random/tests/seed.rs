use dice::rules::{Command, Rules};
use dice::{Dice, Event, Seed};
use omochabox_runtime::testing::Fuzz;
use omochabox_runtime::{replay, Recorded, Runtime, ValueRuntime};

fn rolls(seed: u64, n: usize) -> Vec<u32> {
    let mut rt = ValueRuntime::<Rules>::default();
    rt.command(Command::Reseed { value: seed });
    (0..n)
        .map(|_| match rt.command(Command::Roll { sides: 6 })[0] {
            Event::Rolled { value, .. } => value,
            e => panic!("{e:?}"),
        })
        .collect()
}

#[test]
fn 同じシードなら同じ出目の列になる() {
    assert_eq!(rolls(42, 50), rolls(42, 50));
}

#[test]
fn 違うシードなら違う出目の列になる() {
    assert_ne!(rolls(42, 50), rolls(43, 50));
}

#[test]
fn 出目は面の範囲に収まる() {
    assert!(rolls(7, 500).iter().all(|v| (1..=6).contains(v)));
}

#[test]
fn シードが0でも止まらない() {
    let (a, s) = Seed::new(0).next();
    let (b, _) = s.next();
    assert_ne!(a, 0);
    assert_ne!(a, b);
}

#[test]
fn 記録したコマンド列から同じ結果を再現できる() {
    let mut rt = Recorded::<Rules, _>::new(ValueRuntime::default());
    rt.command(Command::Reseed { value: 99 });
    for sides in [6, 20, 6, 4, 100] {
        rt.command(Command::Roll { sides });
        rt.step();
    }
    let again = replay::<Rules, _>(rt.log(), ValueRuntime::default(), rt.tick());
    assert_eq!(again.state(), rt.state());
}

#[test]
fn ランダムな操作列でも二度流した結果が一致する() {
    // シードを状態に持つので、`Fuzz` の決定論チェック(各シードを2回流して一致を確かめる)に通る。
    Fuzz::<Rules>::new()
        .seeds(1..=50)
        .steps(40)
        .command(|rng, _| {
            if rng.chance(1, 5) {
                Command::Reseed {
                    value: rng.next_u64(),
                }
            } else {
                Command::Roll {
                    sides: rng.below(8) as u32,
                }
            }
        })
        .check(|before: &Dice, after: &Dice, events: &[Event]| {
            let rolled = events
                .iter()
                .filter(|e| matches!(e, Event::Rolled { .. }))
                .count() as u32;
            if after.rolls != before.rolls + rolled {
                return Err("振った回数とイベントが合わない".into());
            }
            Ok(())
        })
        .run();
}
