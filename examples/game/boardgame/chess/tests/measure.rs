//! 遊び手の計測。重いので `#[ignore]`。結果の数値は NOTES に書く。
//!
//! ```text
//! cargo test -p game-boardgame-chess --release --test measure -- --ignored --nocapture
//! ```

mod common;

use game_boardgame_chess::bot::{Style, ROSTER};
use game_boardgame_chess::chess::rules::Rules;
use game_boardgame_chess::chess::{Chess, Side};
use omochabox_bot::Npc;
use omochabox_runtime::testing::{self, parallel, Choices, Fuzz, FuzzRun, Matchup, Seats, Tally};

fn play(white: Npc<Style>, black: Npc<Style>, seeds: u64) -> Vec<FuzzRun<Rules>> {
    parallel(1..=seeds, 0, |seeds| {
        Fuzz::<Rules>::new()
            .seeds(seeds)
            .steps(1000)
            .no_steps()
            .policy(Seats::new().bot(Side::White, white).bot(Side::Black, black))
            .stop_on_finished()
            .determinism(false)
            .round_trip(false)
            .options(|s: &Chess| s.legal_moves().len())
            .run()
    })
}

#[test]
#[ignore = "計測(--release で)"]
fn 遊び手の総当たり表と終わり方() {
    let names: Vec<&str> = ROSTER.iter().map(|n| n.name).collect();
    let table = Matchup::play(&names, |w, b| {
        let runs = play(ROSTER[w], ROSTER[b], 20);
        let tally = Tally::of_by(&runs, |r| Tally::label_with(r, "reason"));
        println!(
            "== 白 {} 対 黒 {}\n{tally}\n{}",
            names[w],
            names[b],
            Choices::of(&runs)
        );
        runs.iter()
            .map(|r| testing::Side::of(r, "white", "black"))
            .collect::<Vec<_>>()
    });
    println!("{table}");
}

/// 仕様: 10 章(強さの順)
#[test]
fn 強さの段は_1つ下の段に勝ち越す() {
    for pair in ["novice", "casual", "skilled"].windows(2) {
        let (low, high) = (common::npc(pair[0]), common::npc(pair[1]));
        let score = |runs: &[FuzzRun<Rules>], won: &str| {
            runs.iter()
                .map(|r| match r.result() {
                    Some("draw") => 1,
                    Some(result) if result == won => 2,
                    _ => 0,
                })
                .sum::<u32>()
        };
        // 先と後を半分ずつ。勝ち 2 点・引き分け 1 点で、半分は GAMES * 2 点
        const GAMES: u64 = 10;
        let got = score(&play(high, low, GAMES), "white_win")
            + score(&play(low, high, GAMES), "black_win");
        assert!(
            got > GAMES as u32 * 2,
            "{} 対 {}: {got} 点",
            high.name,
            low.name
        );
    }
}
