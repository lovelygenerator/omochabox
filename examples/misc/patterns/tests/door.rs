//! door の不変条件と台本(`cargo omochabox pattern apply state-machine` で生成)。

use misc_patterns::door::rules::{Command, Rules};
use misc_patterns::door::{Event, State, TRANSITIONS};
use omochabox_runtime::testing::{Driver, Fuzz, Rng};

fn random(rng: &mut Rng, _: &State) -> Command {
    rng.pick(&[
        Command::Open,
        Command::Close,
        Command::Lock,
        Command::Unlock,
    ])
}

/// 状態が変わったら、表にある遷移の `Moved` が1つだけ出ている。変わらなければ `Ignored` が出ている。
fn check(before: &State, after: &State, events: &[Event]) -> Result<(), String> {
    match events {
        [Event::Moved { from, to }] if from == before && to == after => {
            if TRANSITIONS
                .iter()
                .any(|(_, f, t)| f == before && t == after)
            {
                Ok(())
            } else {
                Err(format!("表にない遷移 {before} → {after}"))
            }
        }
        [Event::Ignored { at, .. }] if at == before && before == after => Ok(()),
        [] if before == after => Ok(()), // 毎ステップのルール(なにもしない)
        _ => Err(format!("{before} → {after} の出来事が合わない: {events:?}")),
    }
}

#[test]
fn ランダムな操作でも状態は表の遷移だけで変わる() {
    Fuzz::<Rules>::new()
        .seeds(1..=50)
        .steps(100)
        .command(random)
        .check(check)
        .run();
}

#[test]
fn 台本どおりに動く() {
    let mut d = Driver::<Rules>::new(State::default()).check(|_, b, a, e| check(b, a, e));
    d.script(include_str!("../scenarios/door.scn"));
    assert_eq!(*d.state(), State::Closed);
}
