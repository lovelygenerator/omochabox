//! 遊び手の計測。重いので `#[ignore]`。結果の数値は NOTES に書く。
//!
//! ```text
//! cargo test -p game-boardgame-gomoku --release --test measure -- --ignored --nocapture
//! ```

mod common;

use std::time::Instant;

use game_boardgame_gomoku::bot::{best, Strategy};
use game_boardgame_gomoku::gomoku::rules::{Command, Rules};
use game_boardgame_gomoku::gomoku::{Gomoku, Rule, Side};
use omochabox::Arg;
use omochabox_runtime::testing::{parallel, Fuzz, FuzzRun, Matchup, Tally};

fn play(rule: Rule, black: Strategy, white: Strategy, seeds: u64) -> Vec<FuzzRun<Rules>> {
    parallel(1..=seeds, 0, |seeds| {
        Fuzz::<Rules>::new()
            .seeds(seeds)
            .steps(230)
            .no_steps()
            .policy(move |rng: &mut _, s: &Gomoku| {
                if s.rule != rule {
                    return Command::Start { rule };
                }
                let strategy = match s.turn {
                    Side::Black => black,
                    Side::White => white,
                };
                common::pick(rng, s, strategy).unwrap_or(Command::Resign)
            })
            .stop_on_finished()
            .determinism(false)
            .run()
    })
}

#[test]
#[ignore = "計測(--release で)"]
fn 遊び手の総当たり表() {
    let names: Vec<String> = Strategy::ALL.iter().map(Strategy::to_string).collect();
    for &rule in Rule::ALL {
        let table = Matchup::play(&names, |b, w| {
            play(rule, Strategy::ALL[b], Strategy::ALL[w], 100)
                .iter()
                .map(|r| omochabox_runtime::testing::Side::of(r, "black", "white"))
                .collect::<Vec<_>>()
        });
        println!("== {rule}\n{table}");
        for s in [Strategy::Guard, Strategy::Reader] {
            println!("{s} どうし\n{}", Tally::of(&play(rule, s, s, 100)));
        }
    }
}

#[test]
#[ignore = "計測(--release で)"]
// 時間は画面に出すだけで、ルールには渡さない
#[allow(clippy::disallowed_methods)]
fn 一手にかかる時間() {
    let (mut longest, mut total, mut moves) = (0, 0, 0);
    for run in play(Rule::Renju, Strategy::Reader, Strategy::Reader, 10) {
        let mut s = Gomoku::default();
        for (_, c) in &run.commands {
            let start = Instant::now();
            best(&s, Strategy::Reader);
            let t = start.elapsed().as_millis();
            (longest, total, moves) = (longest.max(t), total + t, moves + 1);
            s = <Rules as omochabox::RuleSet>::handle(s, c.clone()).state;
        }
    }
    println!("最長 {longest} ms・平均 {} ms", total / moves);
}

/// `scenarios/match.scn` の元。
#[test]
#[ignore = "台本の書き出し"]
fn 対戦を台本に書き出す() {
    println!(
        "{}",
        play(Rule::Renju, Strategy::Reader, Strategy::Reader, 1)[0].scenario()
    );
}
