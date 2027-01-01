//! 不変条件(SPEC 11 章)と公平さ(SPEC 1.1・5.2)。

mod common;

use common::{mirror, random, Match};
use omochabox::{Arg, RuleSet};
use omochabox_runtime::testing::{Coverage, Fixed, Fuzz, Op, Rng, Tally};
use tutorial_paint::check;
use tutorial_paint::paint::rules::{Command, Rules};
use tutorial_paint::paint::{Event, Ignore, Paint, Seat};

fn check_op(
    op: Op<'_, Command>,
    before: &Paint,
    after: &Paint,
    events: &[Event],
) -> Result<(), String> {
    // I-06: 対戦中でないステップは何も変えない
    let step = matches!(op, Op::Step | Op::Rule(_));
    if step
        && before.phase != tutorial_paint::paint::Phase::Playing
        && (before != after || !events.is_empty())
    {
        return Err(format!(
            "I-06: {:?} のステップで状態が変わった",
            before.phase
        ));
    }
    // コマンドは筆の位置もマスも変えない(意図だけを変える。SPEC 4 章)
    if matches!(
        op,
        Op::Command(Command::Steer { .. } | Command::Dash { .. })
    ) && (before.cells != after.cells
        || before
            .brushes
            .iter()
            .zip(&after.brushes)
            .any(|(a, b)| a.at != b.at))
    {
        return Err("コマンドが位置かマスを変えた".into());
    }
    check::invariants(after)
}

fn labels() -> Coverage<Rules> {
    Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason } => Some(format!("ignored:{reason}")),
        Event::Bumped => Some("bumped".into()),
        Event::Blocked { .. } => Some("blocked".into()),
        Event::Painted { from: Some(_), .. } => Some("stolen".into()),
        _ => None,
    })
}

#[test]
fn ランダムな操作でも不変条件が守られる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=30)
        .steps(1500)
        .command_chance(1, 2)
        // I-05(600 ティック ⇔ 決着)は、時間を進めるルールと決着のルールの間では成り立たない。
        // 第1回のようにルールを1つにまとめず、ステップ単位で確かめる
        .check_each_rule(false)
        .policy(Fixed::new([Command::Start { seed: 5 }]).then(random))
        .check_op(check_op)
        .run();
    let mut cover = labels();
    cover.add_runs(&runs);
    cover.assert_all_commands();
    // NotStarted は Fixed が最初に start を与えるので出ない(台本 ignored.scn で確かめる)
    let reasons: Vec<Ignore> = Ignore::ALL
        .iter()
        .copied()
        .filter(|&r| r != Ignore::NotStarted)
        .collect();
    cover.assert_labels_each(reasons, |r| format!("ignored:{r}"));
    cover.assert_labels(&["bumped", "blocked", "stolen"]);
    println!("ランダム: {}", Tally::of(&runs));
}

#[test]
fn 塗る遊び手どうしでも不変条件が守られる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=10)
        .steps(4000)
        .check_each_rule(false)
        .policy(Match::new())
        .check_op(check_op)
        .stop_on_finished()
        .run();
    println!("遊び手: {}", Tally::of(&runs));
    assert!(runs.iter().all(|r| r.result().is_some()));
}

/// SPEC 1.1 公平さ: 盤と操作を点対称に映して席を入れ替えると、毎ティック状態も映したものになる。
#[test]
fn 点対称に映して席を入れ替えると結果も入れ替わる() {
    for seed in 0..20 {
        let mut rng = Rng::new(seed);
        let mut a = Rules::handle(Paint::default(), Command::Start { seed }).state;
        let mut b = Rules::handle(Paint::default(), Command::Start { seed }).state;
        assert_eq!(b, a.mirror(), "岩は点対称");
        for _ in 0..600 {
            for _ in 0..rng.below(3) {
                let c = random(&mut rng, &a);
                if matches!(c, Command::Start { .. }) {
                    continue;
                }
                b = Rules::handle(b, mirror(&c)).state;
                a = Rules::handle(a, c).state;
            }
            a = Rules::step(a).state;
            b = Rules::step(b).state;
            assert_eq!(b, a.mirror(), "seed {seed} tick {}", a.tick);
        }
        let (sa, sb) = (Rules::status(&a), Rules::status(&b));
        let swap = |r: &str| match r {
            "p1_win" => "p2_win".to_string(),
            "p2_win" => "p1_win".to_string(),
            o => o.to_string(),
        };
        assert_eq!(swap(sa.result().unwrap()), sb.result().unwrap());
    }
}

/// SPEC 5.2: 同じティックの2人のコマンドは、どちらを先に当てても同じ状態になる。
#[test]
fn 同じティックの2人の入力はどちらが先でも同じ結果になる() {
    let mut rng = Rng::new(9);
    let mut s = Rules::handle(Paint::default(), Command::Start { seed: 3 }).state;
    for _ in 0..600 {
        let mut by_seat: [Vec<Command>; 2] = [Vec::new(), Vec::new()];
        for _ in 0..rng.below(4) {
            let c = random(&mut rng, &s);
            match c {
                Command::Steer { seat, .. } | Command::Dash { seat } => {
                    by_seat[seat.index()].push(c)
                }
                Command::Start { .. } => {}
            }
        }
        let apply = |mut st: Paint, order: [usize; 2]| {
            for i in order {
                for c in &by_seat[i] {
                    st = Rules::handle(st, c.clone()).state;
                }
            }
            Rules::step(st).state
        };
        let first = apply(s.clone(), [0, 1]);
        assert_eq!(first, apply(s.clone(), [1, 0]), "tick {}", s.tick);
        s = first;
    }
    assert!(s.count(Seat::P1) + s.count(Seat::P2) > 2);
}
