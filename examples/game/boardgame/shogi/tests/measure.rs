//! 遊び手の計測。重いので `#[ignore]`。結果の数値は NOTES に書く。
//!
//! ```text
//! cargo test -p game-boardgame-shogi --release --test measure -- --ignored --nocapture
//! ```

mod common;

use game_boardgame_shogi::bot::{Style, ROSTER};
use game_boardgame_shogi::shogi::rules::Rules;
use game_boardgame_shogi::shogi::{Shogi, Side};
use omochabox_bot::Npc;
use omochabox_runtime::testing::{self, parallel, Choices, Fuzz, FuzzRun, Matchup, Seats, Tally};

fn play(sente: Npc<Style>, gote: Npc<Style>, seeds: u64) -> Vec<FuzzRun<Rules>> {
    parallel(1..=seeds, 0, |seeds| {
        Fuzz::<Rules>::new()
            .seeds(seeds)
            .steps(1000)
            .no_steps()
            .policy(Seats::new().bot(Side::Sente, sente).bot(Side::Gote, gote))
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
    let names: Vec<&str> = ROSTER.iter().map(|n| n.name).collect();
    let table = Matchup::play(&names, |w, b| {
        let runs = play(ROSTER[w], ROSTER[b], 20);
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
        const GAMES: u64 = 5;
        let got = score(&play(high, low, GAMES), "sente_win")
            + score(&play(low, high, GAMES), "gote_win");
        assert!(
            got > GAMES as u32 * 2,
            "{} 対 {}: {got} 点",
            high.name,
            low.name
        );
    }
}
