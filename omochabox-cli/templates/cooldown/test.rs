//! {{name}} の不変条件と台本(`cargo omochabox pattern apply cooldown` で生成)。

use {{crate}}::{{name}}::rules::{Command, Rules};
use {{crate}}::{{name}}::{Event, State, COOLDOWN};
use omochabox_runtime::testing::{Driver, Fuzz, Op};

/// 待ち時間は COOLDOWN を超えない。使えたのは待ち時間が 0 のときだけ。
fn check(
    op: Op<'_, Command>,
    before: &State,
    after: &State,
    events: &[Event],
) -> Result<(), String> {
    if after.cooldown > COOLDOWN {
        return Err(format!(
            "待ち時間 {} が {COOLDOWN} を超えた",
            after.cooldown
        ));
    }
    if let Op::Command(_) = op {
        let used = events.contains(&Event::Used);
        if used != (before.cooldown == 0) {
            return Err(format!(
                "待ち時間 {} で使えたかが合わない: {events:?}",
                before.cooldown
            ));
        }
    }
    Ok(())
}

#[test]
fn ランダムな操作でも待ち時間の間は使えない() {
    Fuzz::<Rules>::new()
        .seeds(1..=50)
        .steps(200)
        .command(|_, _| Command::Use)
        .check_op(check)
        .run();
}

#[test]
fn 台本どおりに動く() {
    let mut d = Driver::<Rules>::new(State::default()).check(check);
    d.script(include_str!("../scenarios/{{name}}.scn"));
    assert_eq!(d.state().used, 2);
}
