//! 塗る遊び手どうしの結果の分布(SPEC 1.1・U-01)。
//! `cargo test -p tutorial-paint --test measure -- --nocapture`

mod common;

use common::Match;
use omochabox_runtime::testing::{Fixed, Fuzz, FuzzRun, Tally};
use tutorial_paint::paint::rules::{Command, Rules};

fn runs(policy: Match) -> Vec<FuzzRun<Rules>> {
    Fuzz::<Rules>::new()
        .seeds(0..100)
        .steps(5000)
        .determinism(false)
        .check_each_rule(false)
        .stop_on_finished()
        .policy(policy)
        .run()
}

#[test]
fn 同じ遊び手どうしの結果の分布() {
    let tally = Tally::of(&runs(Match::new()));
    println!("同じ遊び手: {tally}");
    // U-01: 席に偏らない(大きく偏ったら、ルールか遊び手が席の番号に依っている)
    let (p1, p2) = (tally.get("p1_win"), tally.get("p2_win"));
    assert!(p1.abs_diff(p2) <= 20, "{tally}");
}

#[test]
fn ダッシュを使わない遊び手との結果の分布() {
    let mut m = Match::new();
    m.players[1].dash = false;
    println!("p2 がダッシュなし: {}", Tally::of(&runs(m)));
    let mut m = Match::new();
    m.players[1].reach = 1;
    println!("p2 が1マス先だけ見る: {}", Tally::of(&runs(m)));
}

/// 遊び手どうしの1回の操作を台本にして出す。match.scn の元にする。
/// `PAINT_SEED=1 cargo test -p tutorial-paint --test measure 台本 -- --ignored --nocapture`
#[test]
#[ignore]
fn 遊び手どうしの台本を書き出す() {
    let seed: u64 = std::env::var("PAINT_SEED")
        .map(|s| s.parse().unwrap())
        .unwrap_or(1);
    let runs = Fuzz::<Rules>::new()
        .seeds([0])
        .steps(5000)
        .determinism(false)
        .check_each_rule(false)
        .stop_on_finished()
        .policy(Fixed::new([Command::Start { seed }]).then(Match::new()))
        .run();
    print!("{}", runs[0].scenario());
    println!("# 結果: {:?}", runs[0].status);
}
