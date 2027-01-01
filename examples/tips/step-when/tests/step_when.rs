//! 止めている間のステップは、壁の時計のほかは何も変えないことを `Fuzz` の `check_op` で確かめる。

use omochabox::RuleSet;
use omochabox_runtime::testing::{Fuzz, Op};
use signal::rules::{Command, Rules};
use signal::{Event, Light, Signal};

fn check_op(
    op: Op<'_, Command>,
    before: &Signal,
    after: &Signal,
    events: &[Event],
) -> Result<(), String> {
    // Op::Rule(名前) はステップのルール1つ、Op::Step はステップ全体(check_each_rule(false) のとき)
    let stepping = matches!(op, Op::Step | Op::Rule(_));
    if stepping && before.paused {
        let mut expected = before.clone();
        if matches!(op, Op::Step | Op::Rule("wall")) {
            expected.wall += 1;
        }
        if *after != expected || !events.is_empty() {
            return Err(format!(
                "止めている間に {op:?} で変わった: {before:?} → {after:?}"
            ));
        }
    }
    Ok(())
}

#[test]
fn 止めている間は壁の時計だけが進む() {
    Fuzz::<Rules>::new()
        .seeds(0..30)
        .steps(100)
        .command_chance(1, 4)
        .command(|rng, _| {
            if rng.chance(1, 2) {
                Command::Pause
            } else {
                Command::Resume
            }
        })
        .check_op(check_op)
        .run();
}

#[test]
fn 動かしていれば青は4ステップで黄になる() {
    let mut s = Signal::default();
    for _ in 0..3 {
        s = Rules::step(s).state;
    }
    assert_eq!(s.light, Light::Green);
    let out = Rules::step(s);
    assert_eq!(
        out.events,
        vec![Event::Changed {
            light: Light::Yellow
        }]
    );
}

#[test]
fn 止めると信号は変わらず壁の時計は進む() {
    let mut s = Rules::handle(Signal::default(), Command::Pause).state;
    for _ in 0..10 {
        s = Rules::step(s).state;
    }
    assert_eq!((s.light, s.elapsed, s.wall), (Light::Green, 0, 10));
}
