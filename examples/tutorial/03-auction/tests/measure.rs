//! 遊び手どうしの順位(SPEC 1.1)。
//! `cargo test -p tutorial-auction --test measure -- --nocapture`

mod common;

use common::{Strategy, Table};
use omochabox_runtime::testing::{Fixed, Fuzz, FuzzRun, Tally};
use tutorial_auction::auction::rules::{Command, Rules};

fn runs(table: Vec<Strategy>) -> Vec<FuzzRun<Rules>> {
    Fuzz::<Rules>::new()
        .seeds(0..100)
        .steps(200)
        .determinism(false)
        .stop_on_finished()
        .policy(Table(table))
        .run()
}

/// 1位の組の席を数える(同順位なら組の全員に1ずつ)。結果のラベルは `finished` の1種類なので、順位で数える。
fn firsts(runs: &[FuzzRun<Rules>], name: impl Fn(&str) -> String) -> Tally {
    let mut t = Tally::new();
    for r in runs {
        let status = r.status.as_ref().expect("決着している");
        for seat in &status.ranking()[0] {
            t.count(name(seat));
        }
        if status.ranking()[0].len() > 1 {
            t.count("同順位の1位");
        }
    }
    t
}

#[test]
fn 同じ遊び手どうしは席に偏らない() {
    for n in 3..=5usize {
        let t = firsts(&runs(vec![Strategy::Random; n]), str::to_string);
        println!("{n}人 でたらめどうしの1位: {t}");
        let counts: Vec<usize> = (1..=n).map(|i| t.get(&format!("p{i}"))).collect();
        let (lo, hi) = (counts.iter().min().unwrap(), counts.iter().max().unwrap());
        assert!(hi - lo <= 25, "{t}");
    }
}

#[test]
fn 入札の仕方ごとの1位() {
    use Strategy::*;
    let tables = [
        vec![Honest, Modest, Random],
        vec![Honest, Modest, Random, Random],
        vec![Honest, Modest, Random, Random, Random],
        vec![Honest, Honest, Modest, Modest, Random],
    ];
    for table in tables {
        let names: Vec<String> = table.iter().map(|s| format!("{s:?}")).collect();
        let t = firsts(&runs(table.clone()), |seat| {
            let i: usize = seat[1..].parse().unwrap();
            format!("{seat}({})", names[i - 1])
        });
        println!("{}人: {t}", table.len());
    }
}

/// 5人の遊び手の1回の操作を台本にして出す。match5.scn の元にする。
/// `AUCTION_SEED=1 cargo test -p tutorial-auction --test measure 台本 -- --ignored --nocapture`
#[test]
#[ignore]
fn 遊び手どうしの台本を書き出す() {
    use Strategy::*;
    let seed: u64 = std::env::var("AUCTION_SEED")
        .map(|s| s.parse().unwrap())
        .unwrap_or(1);
    let runs = Fuzz::<Rules>::new()
        .seeds([0])
        .steps(200)
        .determinism(false)
        .stop_on_finished()
        .policy(
            Fixed::new([Command::Start { players: 5, seed }])
                .then(Table(vec![Honest, Modest, Random, Random, Random])),
        )
        .run();
    print!("{}", runs[0].scenario());
    println!("# 結果: {:?}", runs[0].status);
}
