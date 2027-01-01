//! {{name}} の不変条件と台本(`cargo omochabox pattern apply resource` で生成)。

use {{crate}}::{{name}}::rules::{Command, Rules};
use {{crate}}::{{name}}::{Event, State, MAX};
use omochabox_runtime::testing::{Driver, Fuzz, Rng};

fn random(rng: &mut Rng, _: &State) -> Command {
    let amount = rng.below(u64::from(MAX) + 3) as u32;
    if rng.chance(1, 2) {
        Command::Gain { amount }
    } else {
        Command::Spend { amount }
    }
}

/// 量は MAX を超えない。増減は出来事の量と合う。
fn check(before: &State, after: &State, events: &[Event]) -> Result<(), String> {
    if after.amount > MAX {
        return Err(format!("量 {} が上限 {MAX} を超えた", after.amount));
    }
    let expected = events
        .iter()
        .fold(i64::from(before.amount), |n, e| match e {
            Event::Gained { amount, .. } => n + i64::from(*amount),
            Event::Spent { amount } => n - i64::from(*amount),
            Event::Ignored { .. } => n,
        });
    if expected != i64::from(after.amount) {
        return Err(format!(
            "量 {} → {} が出来事 {events:?} と合わない",
            before.amount, after.amount
        ));
    }
    Ok(())
}

#[test]
fn ランダムな操作でも量は上限を超えず出来事と合う() {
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
    d.script(include_str!("../scenarios/{{name}}.scn"));
    assert_eq!(d.state().amount, MAX - 1);
}
