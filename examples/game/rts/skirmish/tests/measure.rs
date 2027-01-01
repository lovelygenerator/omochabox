//! 遊び手の計測(SPEC 1.1・U-04)。既定では走らない。
//!
//! cargo test --release -p game-rts-skirmish --test measure -- --ignored --nocapture

mod common;

use common::{Match, Strategy};
use game_rts_skirmish::skirmish::rules::Rules;
use game_rts_skirmish::skirmish::{Battlefield, Team};
use omochabox_runtime::testing::{Fuzz, Matchup, Side, Tally};

/// 陣営の優勢度: 拠点の体力とユニットの体力の合計(展開の推移の計測用)。
fn strength(state: &Battlefield, team: Team) -> i64 {
    let units: u32 = state
        .units()
        .iter()
        .filter(|u| u.team == team)
        .map(|u| u.hp.0)
        .sum();
    i64::from(state.base(team).hp.0 + units)
}

fn play(red: Strategy, blue: Strategy, seeds: u64) -> Tally {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=seeds)
        .steps(20_000)
        .policy(Match::new(red, blue))
        .trace(|s: &Battlefield| vec![strength(s, Team::Red), strength(s, Team::Blue)])
        .stop_on_finished()
        .determinism(false)
        .round_trip(false)
        .run();
    let mut tally = Tally::of(&runs);
    tally.swings(&runs, 50);
    tally
}

#[test]
#[ignore]
fn 作戦の総当たり() {
    for red in Strategy::ALL {
        for blue in Strategy::ALL {
            let tally = play(red, blue, 100);
            println!("{} 対 {}: {tally}", red.name(), blue.name());
        }
    }
}

/// 作戦の総当たり表: 勝率の行列・陣営の偏り・支配される作戦・三すくみ。
#[test]
#[ignore]
fn 作戦の総当たり表() {
    let names = Strategy::ALL.map(Strategy::name);
    let table = Matchup::play(&names, |red, blue| {
        Fuzz::<Rules>::new()
            .seeds(1..=100)
            .steps(20_000)
            .policy(Match::new(Strategy::ALL[red], Strategy::ALL[blue]))
            .stop_on_finished()
            .determinism(false)
            .round_trip(false)
            .run()
            .iter()
            .map(|r| Side::of(r, "red", "blue"))
            .collect::<Vec<_>>()
    });
    println!("{table}");
}

/// 遊び手どうしの対戦を台本に書き出す(`scenarios/match.scn` の元)。
#[test]
#[ignore]
fn 対戦を台本に書き出す() {
    let run = Fuzz::<Rules>::new()
        .seeds([1])
        .steps(20_000)
        .policy(Match::new(Strategy::Counter, Strategy::Mixed))
        .stop_on_finished()
        .run()
        .remove(0);
    println!("{:?}", run.result());
    println!("{}", run.scenario());
}
