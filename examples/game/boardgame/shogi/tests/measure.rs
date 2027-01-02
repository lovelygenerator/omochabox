//! 遊び手の計測。重いので `#[ignore]`。結果の数値は NOTES に書く。
//!
//! ```text
//! cargo test -p game-boardgame-shogi --release --test measure -- --ignored --nocapture
//! ```

mod common;

use game_boardgame_shogi::bot::Strategy;
use game_boardgame_shogi::shogi::rules::{Command, Rules};
use game_boardgame_shogi::shogi::{Shogi, Side};
use omochabox::Arg;
use omochabox_runtime::testing::{self, parallel, Choices, Fuzz, FuzzRun, Matchup, Tally};

fn play(sente: Strategy, gote: Strategy, seeds: u64) -> Vec<FuzzRun<Rules>> {
    parallel(1..=seeds, 0, |seeds| {
        Fuzz::<Rules>::new()
            .seeds(seeds)
            .steps(1000)
            .no_steps()
            .policy(move |rng: &mut _, s: &Shogi| {
                let strategy = match s.position.turn {
                    Side::Sente => sente,
                    Side::Gote => gote,
                };
                common::pick(rng, s, strategy).unwrap_or(Command::Resign)
            })
            .stop_on_finished()
            .determinism(false)
            .round_trip(false)
            .options(|s: &Shogi| s.legal_moves().len())
            .run()
    })
}

#[test]
#[ignore = "計測(--release で)"]
fn 遊び手の総当たり表と終わり方() {
    let names: Vec<String> = Strategy::ALL.iter().map(Strategy::to_string).collect();
    let table = Matchup::play(&names, |w, b| {
        let runs = play(Strategy::ALL[w], Strategy::ALL[b], 40);
        let tally = Tally::of_by(&runs, |r| Tally::label_with(r, "reason"));
        println!(
            "== 先手 {} 対 後手 {}\n{tally}\n{}",
            names[w],
            names[b],
            Choices::of(&runs)
        );
        runs.iter()
            .map(|r| testing::Side::of(r, "sente", "gote"))
            .collect::<Vec<_>>()
    });
    println!("{table}");
}
