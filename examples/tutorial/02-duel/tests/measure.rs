//! 遊び手どうしの結果の分布(SPEC 1.1)。
//! `cargo test -p tutorial-duel --test measure -- --nocapture`

mod common;

use common::{Pair, Strategy};
use omochabox_runtime::testing::{Fixed, Fuzz, FuzzRun, Tally};
use tutorial_duel::duel::rules::{Command, Rules};

fn runs(pair: Pair) -> Vec<FuzzRun<Rules>> {
    Fuzz::<Rules>::new()
        .seeds(0..100)
        .steps(100)
        .determinism(false)
        .stop_on_finished()
        .policy(pair)
        .run()
}

#[test]
fn 同じ遊び手どうしは席に偏らない() {
    for s in [Strategy::Random, Strategy::Match, Strategy::Greedy] {
        let tally = Tally::of(&runs(Pair([s, s])));
        println!("{s:?} どうし: {tally}");
        let (p1, p2) = (tally.get("p1_win"), tally.get("p2_win"));
        assert!(p1.abs_diff(p2) <= 25, "{tally}");
    }
}

#[test]
fn 遊び手の組み合わせごとの結果() {
    use Strategy::*;
    for pair in [[Match, Random], [Greedy, Random], [Greedy, Match]] {
        println!(
            "p1 {:?} / p2 {:?}: {}",
            pair[0],
            pair[1],
            Tally::of(&runs(Pair(pair)))
        );
    }
}

/// 遊び手どうしの1回の操作を台本にして出す。match.scn の元にする。
/// `DUEL_SEED=1 cargo test -p tutorial-duel --test measure 台本 -- --ignored --nocapture`
#[test]
#[ignore]
fn 遊び手どうしの台本を書き出す() {
    let seed: u64 = std::env::var("DUEL_SEED")
        .map(|s| s.parse().unwrap())
        .unwrap_or(1);
    let runs = Fuzz::<Rules>::new()
        .seeds([0])
        .steps(100)
        .determinism(false)
        .stop_on_finished()
        .policy(
            Fixed::new([Command::Start { seed }]).then(Pair([Strategy::Greedy, Strategy::Match])),
        )
        .run();
    print!("{}", runs[0].scenario());
    println!("# 結果: {:?}", runs[0].status);
}
