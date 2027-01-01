//! 不変条件(SPEC 11 章)・見え方(6 章)・出す順(5.2)。

mod common;

use common::{random, Pair, Strategy};
use omochabox::{Arg, RuleSet, Scope, Seen, Visibility};
use omochabox_runtime::testing::{Coverage, Fixed, Fuzz, Op, Rng, Tally};
use tutorial_duel::check;
use tutorial_duel::duel::rules::{Command, Rules};
use tutorial_duel::duel::{Card, Duel, Event, Ignore, Phase, Role, Seat};

fn check_op(
    op: Op<'_, Command>,
    before: &Duel,
    after: &Duel,
    events: &[Event],
) -> Result<(), String> {
    // I-05: 2人とも出していないステップは何も変えない(相手を待つ)
    if matches!(op, Op::Step | Op::Rule(_))
        && !before.both_played()
        && (before != after || !events.is_empty())
    {
        return Err(format!(
            "I-05: {:?} のステップで状態が変わった",
            before.phase
        ));
    }
    // I-02: 始めた後、手札は減るだけ(開いた札が手札に戻らない)
    if before.phase != Phase::Ready {
        for seat in Seat::BOTH {
            let (b, a) = (before.hands[seat.index()], after.hands[seat.index()]);
            if a.cards().any(|c| !b.has(c)) {
                return Err(format!("I-02: {seat} の手札が増えた {b:?} → {a:?}"));
            }
        }
    }
    // I-04: 待っている役割 = 出していない席
    let status = Rules::status(after);
    if status.is_awaiting() && after.phase == Phase::Bidding {
        let want: Vec<String> = after.waiting().iter().map(Seat::to_string).collect();
        if status.awaiting_roles() != want.as_slice() {
            return Err(format!(
                "I-04: 待つ役割 {:?} ≠ {want:?}",
                status.awaiting_roles()
            ));
        }
    }
    check::invariants(after)
}

fn labels() -> Coverage<Rules> {
    Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason, .. } => Some(format!("ignored:{reason}")),
        Event::Tied { .. } => Some("tied".into()),
        Event::Won { points, .. } if *points > 8 => Some("won_carry".into()),
        _ => None,
    })
}

#[test]
fn ランダムな操作でも不変条件が守られる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=50)
        .steps(300)
        .command_chance(3, 4)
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
    cover.assert_labels(&["tied", "won_carry"]);
    // 引き分けはでたらめな操作では出にくい(台本 draw.scn で確かめる)
    cover.assert_results(&["p1_win", "p2_win"]);
    println!("ランダム: {}", Tally::of(&runs));
}

#[test]
fn 遊び手どうしでも不変条件が守られる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=30)
        .steps(100)
        .policy(Pair([Strategy::Match, Strategy::Greedy]))
        .check_op(check_op)
        .stop_on_finished()
        .run();
    assert!(runs.iter().all(|r| r.result().is_some()));
}

/// SPEC 1.1 見え方: 開く前の札は、出した席(と審判)にしか見えない。イベントもコマンドの行も。
#[test]
fn 開く前の札は出した席にしか見えない() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=20)
        .steps(100)
        .policy(Pair([Strategy::Random, Strategy::Random]))
        .stop_on_finished()
        .run();
    let roles = Rules::roles(&Duel::default());
    let mut checked = 0;
    for run in &runs {
        for e in &run.events {
            let Event::Played { seat, .. } = e else {
                continue;
            };
            for role in &roles {
                let seen = Rules::event_scope(e).seen_by(Some(role));
                match (role, seen) {
                    (Role::Seat(s), Seen::Same) if s == seat => {}
                    (_, Seen::Other(Event::Played { card: None, .. })) => {}
                    (role, seen) => panic!("{role} から {e:?} が {seen:?} に見える"),
                }
            }
            checked += 1;
        }
        for (_, c) in &run.commands {
            let Command::Play { seat, .. } = c else {
                continue;
            };
            for role in &roles {
                let own = *role == Role::Seat(*seat);
                let seen = Rules::command_scope(c).seen_by(Some(role));
                assert_eq!(matches!(seen, Seen::Same), own, "{role} から {c:?}");
            }
        }
        // シードは審判だけ
        assert!(matches!(
            Rules::event_scope(&Event::Started { seed: Some(run.seed) }),
            Scope::Redacted { ref full, .. } if full.is_empty()
        ));
    }
    assert!(checked > 0);
}

/// SPEC 5.2: 2人のどちらが先に出しても、開いた後の状態は同じ。
#[test]
fn 出す順を入れ替えても結果は同じ() {
    let mut rng = Rng::new(3);
    for seed in 0..30 {
        let mut s = Rules::handle(Duel::default(), Command::Start { seed }).state;
        while s.phase == Phase::Bidding {
            let pick = |rng: &mut Rng, seat: Seat, s: &Duel| {
                let hand: Vec<Card> = s.hands[seat.index()].cards().collect();
                Command::Play {
                    seat,
                    card: rng.pick(&hand),
                }
            };
            let (a, b) = (pick(&mut rng, Seat::P1, &s), pick(&mut rng, Seat::P2, &s));
            let first = Rules::handle(Rules::handle(s.clone(), a.clone()).state, b.clone()).state;
            let second = Rules::handle(Rules::handle(s.clone(), b).state, a).state;
            let (first, second) = (Rules::step(first).state, Rules::step(second).state);
            assert_eq!(first, second, "seed {seed} 回 {}", s.round);
            s = first;
        }
    }
}
