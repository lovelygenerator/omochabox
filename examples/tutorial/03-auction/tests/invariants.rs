//! 不変条件(SPEC 11 章)・見え方(6 章)・入札の順(5.2)。

mod common;

use common::{random, Strategy, Table};
use omochabox::{Arg, RuleSet, Seen, Visibility};
use omochabox_runtime::testing::{Coverage, Fixed, Fuzz, Op, Rng, Tally};
use tutorial_auction::auction::rules::{Command, Rules};
use tutorial_auction::auction::{Auction, Event, Ignore, Phase, Role, Seat, START_COINS};
use tutorial_auction::check;

fn check_op(
    op: Op<'_, Command>,
    before: &Auction,
    after: &Auction,
    events: &[Event],
) -> Result<(), String> {
    // I-05: 全員が入札していないステップは何も変えない(全員を待つ)
    if matches!(op, Op::Step | Op::Rule(_))
        && !before.all_bid()
        && (before != after || !events.is_empty())
    {
        return Err(format!(
            "I-05: {:?} のステップで状態が変わった",
            before.phase
        ));
    }
    // I-02: 所持金が減るのは落札のときだけで、減った額は落札額
    if before.phase == Phase::Bidding {
        for seat in before.seats() {
            let i = seat.index();
            let paid: u32 = events
                .iter()
                .filter_map(|e| match e {
                    Event::Sold { seat: s, price, .. } if *s == seat => Some(*price),
                    _ => None,
                })
                .sum();
            if before.coins[i] != after.coins[i] + paid {
                return Err(format!(
                    "I-02: {seat} の所持金 {} → {}(払った {paid})",
                    before.coins[i], after.coins[i]
                ));
            }
        }
    }
    // I-04: 待っている役割 = 入札していない人数の内の席の全部
    let status = Rules::status(after);
    if after.phase == Phase::Bidding && status.is_awaiting() {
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
        Event::Unsold { .. } => Some("unsold".into()),
        Event::Sold { .. } => Some("sold".into()),
        _ => None,
    })
}

#[test]
fn ランダムな操作でも不変条件が守られる() {
    let mut cover = labels();
    for players in 3..=5u8 {
        let runs = Fuzz::<Rules>::new()
            .seeds(1..=30)
            .steps(400)
            .command_chance(3, 4)
            .policy(Fixed::new([Command::Start { players, seed: 5 }]).then(random))
            .check_op(check_op)
            .run();
        cover.add_runs(&runs);
        println!("{players}人 ランダム: {}", Tally::of(&runs));
    }
    cover.assert_all_commands();
    // NotStarted と BadPlayers は始めに正しい start を与えるので出ない(台本 ignored.scn で確かめる)
    let reasons: Vec<Ignore> = Ignore::ALL
        .iter()
        .copied()
        .filter(|&r| r != Ignore::NotStarted && r != Ignore::BadPlayers)
        .collect();
    cover.assert_labels_each(reasons, |r| format!("ignored:{r}"));
    cover.assert_labels(&["sold", "unsold"]);
    cover.assert_results(&["finished"]);
}

#[test]
fn 遊び手どうしでも不変条件が守られる() {
    use Strategy::*;
    for table in [vec![Honest, Modest, Random], vec![Honest; 5]] {
        let runs = Fuzz::<Rules>::new()
            .seeds(1..=20)
            .steps(200)
            .policy(Table(table))
            .check_op(check_op)
            .stop_on_finished()
            .run();
        assert!(runs.iter().all(|r| r.result() == Some("finished")));
    }
}

/// SPEC 1.1 見え方: 他人の入札額は誰にも、品の値打ちは落札した人にしか見えない。全役割(人数で変わる)について。
#[test]
fn 入札額と値打ちは本人にしか見えない() {
    let mut checked = 0;
    for players in 3..=5u8 {
        let runs = Fuzz::<Rules>::new()
            .seeds(1..=10)
            .steps(200)
            .policy(Table(vec![Strategy::Random; usize::from(players)]))
            .stop_on_finished()
            .run();
        for run in &runs {
            let roles = Rules::roles(&run.state);
            assert_eq!(roles.len(), usize::from(players) + 1, "観戦者 + 人数");
            for e in &run.events {
                let owner = match e {
                    Event::Bid { seat, .. } | Event::Appraised { seat, .. } => *seat,
                    _ => continue,
                };
                for role in &roles {
                    let seen = Rules::event_scope(e).seen_by(Some(role));
                    let ok = match (e, seen) {
                        (_, Seen::Same) => *role == Role::Seat(owner),
                        (Event::Bid { .. }, Seen::Other(Event::Bid { amount: None, .. })) => true,
                        (Event::Appraised { .. }, Seen::Hidden) => true,
                        _ => false,
                    };
                    assert!(ok, "{role} から {e:?}");
                }
                checked += 1;
            }
            for (_, c) in &run.commands {
                for role in &roles {
                    let seen = Rules::command_scope(c).seen_by(Some(role));
                    let own = matches!(c, Command::Bid { seat, .. } if *role == Role::Seat(*seat));
                    assert_eq!(matches!(seen, Seen::Same), own, "{role} から {c:?}");
                }
            }
        }
    }
    assert!(checked > 0);
    assert_eq!(Rules::roles(&Auction::default()), vec![Role::Spectator]);
}

/// SPEC 5.2: 入札した順を入れ替えても、開いた後の状態は同じ。
#[test]
fn 入札の順を入れ替えても結果は同じ() {
    let mut rng = Rng::new(4);
    for seed in 0..30 {
        let players = 3 + (seed % 3) as u8;
        let mut s = Rules::handle(Auction::default(), Command::Start { players, seed }).state;
        while s.phase == Phase::Bidding {
            let mut bids: Vec<Command> = s
                .seats()
                .map(|seat| Command::Bid {
                    seat,
                    amount: rng.below(u64::from(s.coins[seat.index()]) + 1) as u32,
                })
                .collect();
            let apply = |st: &Auction, order: &[Command]| {
                let st = order
                    .iter()
                    .fold(st.clone(), |st, c| Rules::handle(st, c.clone()).state);
                Rules::step(st).state
            };
            let first = apply(&s, &bids);
            bids.reverse();
            assert_eq!(first, apply(&s, &bids), "seed {seed} 回 {}", s.round);
            s = first;
        }
        let spent: u32 = s.seats().map(|x| START_COINS - s.coins[x.index()]).sum();
        assert!(spent <= START_COINS * u32::from(players));
    }
}
