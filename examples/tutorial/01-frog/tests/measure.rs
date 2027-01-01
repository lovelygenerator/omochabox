//! 前を見る遊び手で、結果の分布を数える(SPEC 1.1・U-01)。
//! `cargo test -p tutorial-frog --test measure -- --nocapture`

mod common;

use common::Cautious;
use omochabox_runtime::testing::{Fixed, Fuzz, FuzzRun, Tally};
use tutorial_frog::frog::rules::{Command, Rules};

/// 100 シード流す(遊び手が `start` のシードも乱数から選ぶので、盤の並びもシードごとに違う)。
fn runs(look: u64) -> Vec<FuzzRun<Rules>> {
    Fuzz::<Rules>::new()
        .seeds(0..100)
        .steps(10_000)
        .determinism(false)
        .check_each_rule(false)
        .stop_on_finished()
        .commands_per_step(1)
        .policy(Cautious::new().look(look))
        .run()
}

#[test]
fn 前を見る遊び手の結果の分布() {
    for look in [1, 3] {
        let runs = runs(look);
        // clear は残りの命で分ける。得点などの属性は最小・中央・最大・平均
        let tally = Tally::of_by(&runs, |r| Tally::label_with(r, "lives"));
        println!("{look} ティック先まで見る: {tally}");
        if look == 3 {
            // U-01: クリアも失敗もする(数値の良し悪しは論じない)
            let all = Tally::of(&runs);
            assert!(all.get("clear") > 0 && all.get("gameover") > 0, "{all}");
        }
    }
}

/// 遊び手の1回の操作を台本(`@T コマンド`)にして出す。clear.scn の元にする。
/// `FROG_SEED=1 cargo test -p tutorial-frog --test measure 台本 -- --ignored --nocapture`
#[test]
#[ignore]
fn 前を見る遊び手の台本を書き出す() {
    let seed: u64 = std::env::var("FROG_SEED")
        .map(|s| s.parse().unwrap())
        .unwrap_or(1);
    let runs = Fuzz::<Rules>::new()
        .seeds([0])
        .steps(10_000)
        .determinism(false)
        .stop_on_finished()
        .commands_per_step(1)
        .policy(Fixed::new([Command::Start { seed }]).then(Cautious::new()))
        .run();
    print!("{}", runs[0].scenario());
    println!("# 結果: {:?}", runs[0].state.phase);
}
