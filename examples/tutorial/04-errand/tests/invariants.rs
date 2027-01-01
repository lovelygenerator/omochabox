//! 不変条件(SPEC 11 章)を、全体のランダムな操作・頼まれ事を進める遊び手・戦闘だけのランダムな操作で確かめる。

mod common;

use common::{random, random_battle, Hero};
use omochabox::Arg;
use omochabox_runtime::testing::{Coverage, Fixed, Fuzz, Op, Tally};
use tutorial_errand::battle::{self, Battle};
use tutorial_errand::check;
use tutorial_errand::data::Foe;
use tutorial_errand::errand::rules::{Command, Rules};
use tutorial_errand::errand::{Errand, Event, Ignore, Phase};

fn check_op(
    op: Op<'_, Command>,
    before: &Errand,
    after: &Errand,
    events: &[Event],
) -> Result<(), String> {
    // I-06: ステップは何も変えない。決着の後のコマンドは無視だけ
    let frozen = matches!(op, Op::Step | Op::Rule(_)) || matches!(before.phase, Phase::Finished(_));
    let only_ignored = events.iter().all(|e| matches!(e, Event::Ignored { .. }));
    if frozen && (before != after || !only_ignored) {
        return Err(format!("I-06: {op:?} で状態が変わった"));
    }
    check::transition(before, after)?;
    check::errand(after)
}

fn labels() -> Coverage<Rules> {
    Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason } => Some(format!("ignored:{reason}")),
        Event::Battle(battle::Event::Ignored { reason }) => {
            Some(format!("battle_ignored:{reason}"))
        }
        Event::Battle(battle::Event::Charged) => Some("charged".into()),
        Event::Battle(battle::Event::Enraged) => Some("enraged".into()),
        _ => None,
    })
}

#[test]
fn ランダムな操作でも不変条件が守られる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=40)
        .steps(800)
        .no_steps()
        .policy(Fixed::new([Command::Start { seed: 2 }]).then(random))
        .check_op(check_op)
        .run();
    let mut cover = labels();
    cover.add_runs(&runs);
    cover.assert_all_commands();
    // NotStarted は Fixed が最初に start を与えるので出ない。BagFull は薬を3つ持つまでお金が続かない。
    // どちらも台本 ignored.scn で確かめる
    let reasons: Vec<Ignore> = Ignore::ALL
        .iter()
        .copied()
        .filter(|&r| r != Ignore::NotStarted && r != Ignore::BagFull)
        .collect();
    cover.assert_labels_each(reasons, |r| format!("ignored:{r}"));
    println!("ランダム: {}", Tally::of(&runs));
}

#[test]
fn 頼まれ事を進める遊び手でも不変条件が守られる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=20)
        .steps(3000)
        .no_steps()
        .policy(Hero::new())
        .check_op(check_op)
        .stop_on_finished()
        .run();
    let mut cover = labels();
    cover.add_runs(&runs);
    cover.assert_labels(&["charged", "enraged"]);
    cover.assert_results(&["clear"]);
    println!("遊び手: {}", Tally::of(&runs));
}

fn check_battle(
    op: Op<'_, battle::rules::Command>,
    before: &Battle,
    after: &Battle,
    _: &[battle::Event],
) -> Result<(), String> {
    // B-I2: 決着の後は変わらない
    if before.end().is_some() && before != after {
        return Err(format!("B-I2: {op:?} で決着の後の状態が変わった"));
    }
    check::battle(after)
}

/// 戦闘のルール集合は、全体と別に確かめられる(SPEC 1.3)。
#[test]
fn 戦闘だけでも不変条件が守られる() {
    let mut cover = Coverage::<battle::rules::Rules>::new().labeler(|e| match e {
        battle::Event::Ignored { reason } => Some(format!("{reason}")),
        _ => None,
    });
    for foe in Foe::ALL {
        let begin = battle::rules::Command::Begin {
            foe: *foe,
            hp: 30,
            potions: 2,
            sword: true,
            seed: 1,
        };
        let runs = Fuzz::<battle::rules::Rules>::new()
            .seeds(1..=30)
            .steps(60)
            .no_steps()
            .policy(Fixed::new([begin]).then(random_battle))
            .check_op(check_battle)
            .run();
        cover.add_runs(&runs);
        println!("{foe}: {}", Tally::of(&runs));
    }
    cover.assert_all_commands();
    // AlreadyBegun は Fixed が begin を1回だけ与えるので出ない(台本 battle/ignored.scn で確かめる)
    cover.assert_labels(&["not_fighting", "no_potion", "full_hp", "cannot_run"]);
    cover.assert_results(&["won", "fled", "lost"]);
}
