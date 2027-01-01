//! 不変条件(SPEC 11 章 I-01〜I-06)を、ランダムな操作と前を見る遊び手で確かめる。

mod common;

use common::{random, Cautious};
use omochabox::Arg;
use omochabox_runtime::testing::{Coverage, Fixed, Fuzz, Op, Tally};
use tutorial_frog::check;
use tutorial_frog::frog::rules::{Command, Rules};
use tutorial_frog::frog::{Cause, Crossing, Event, Ignore};

fn check_op(
    op: Op<'_, Command>,
    before: &Crossing,
    after: &Crossing,
    events: &[Event],
) -> Result<(), String> {
    // I-06: 遊んでいない間のステップは状態を変えず、何も起こさない
    let step = matches!(op, Op::Step | Op::Rule(_));
    if step && !before.playing() && (before != after || !events.is_empty()) {
        return Err(format!(
            "I-06: {:?} のステップで状態が変わった",
            before.phase
        ));
    }
    check::transition(before, after)?;
    check::invariants(after)
}

fn labels() -> Coverage<Rules> {
    Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason } => Some(format!("ignored:{reason}")),
        Event::Died { cause, .. } => Some(format!("died:{cause}")),
        _ => None,
    })
}

#[test]
fn ランダムな操作でも不変条件が守られる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=40)
        .steps(1500)
        .command_chance(1, 3)
        .policy(Fixed::new([Command::Start { seed: 7 }]).then(random))
        .check_op(check_op)
        .run();
    let mut cover = labels();
    cover.add_runs(&runs);
    cover.assert_all_commands();
    // NotStarted は Fixed が最初に start を与えるので出ない(台本 ignored.scn で確かめる)。
    // 4方向を同じ割合で跳ぶと道路で車にひかれて終わり、ほかの死因は出ない(遊び手のほうで確かめる)
    cover.assert_labels(&[
        "ignored:already_started",
        "ignored:finished",
        "ignored:edge",
        "died:car",
    ]);
    cover.assert_results(&["gameover"]);
    println!("ランダム: {}", Tally::of(&runs));
}

#[test]
fn 前を見る遊び手でも不変条件が守られる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=30)
        .steps(5000)
        .commands_per_step(1)
        .policy(Cautious::new().slip(1, 30))
        .check_op(check_op)
        .stop_on_finished()
        .run();
    let mut cover = labels();
    cover.add_runs(&runs);
    println!("うっかりする遊び手: {}", Tally::of(&runs));
    // 時間切れは、待ち続けないと起きない(台本 timeout.scn で確かめる)
    let causes: Vec<Cause> = Cause::ALL
        .iter()
        .copied()
        .filter(|&c| c != Cause::TimeUp)
        .collect();
    cover.assert_labels_each(causes, |c| format!("died:{c}"));
    cover.assert_results(&["clear", "gameover"]);
}

#[test]
fn 受け付けない理由はすべて台本の名前で往復できる() {
    for r in Ignore::ALL {
        assert_eq!(r.to_string().parse::<Ignore>().ok(), Some(*r));
    }
}
