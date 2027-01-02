//! 遊び手の計測。重いので `#[ignore]`。結果の数値は NOTES に書く。
//!
//! ```text
//! cargo test -p game-boardgame-reversi --release --test measure -- --ignored --nocapture
//! ```

mod common;

use game_boardgame_reversi::bot::{Style, ROSTER};
use game_boardgame_reversi::reversi::rules::Rules;
use game_boardgame_reversi::reversi::{Event, Reversi, Side};
use omochabox::Arg;
use omochabox_bot::Npc;
use omochabox_runtime::testing::{parallel, Choices, Fuzz, FuzzRun, Matchup, Seats, Tally};

fn play(black: Npc<Style>, white: Npc<Style>, seeds: u64) -> Vec<FuzzRun<Rules>> {
    parallel(1..=seeds, 0, |seeds| {
        Fuzz::<Rules>::new()
            .seeds(seeds)
            .steps(70)
            .no_steps()
            .policy(Seats::new().bot(Side::Black, black).bot(Side::White, white))
            .stop_on_finished()
            .determinism(false)
            .options(|s: &Reversi| s.legal_moves().len())
            .trace(|s: &Reversi| {
                Side::ALL
                    .iter()
                    .map(|&x| i64::from(s.board.count(x)))
                    .collect()
            })
            .run()
    })
}

#[test]
#[ignore = "計測(--release で)"]
fn 遊び手の総当たり表() {
    let names: Vec<&str> = ROSTER.iter().map(|n| n.name).collect();
    let table = Matchup::play(&names, |b, w| {
        play(ROSTER[b], ROSTER[w], 100)
            .iter()
            .map(|r| omochabox_runtime::testing::Side::of(r, "black", "white"))
            .collect::<Vec<_>>()
    });
    println!("{table}");
}

#[test]
#[ignore = "計測(--release で)"]
fn 選択の幅とパスと逆転() {
    for s in ["novice", "expert"].map(common::npc) {
        let runs = play(s, s, 200);
        let passes = runs
            .iter()
            .flat_map(|r| &r.events)
            .filter(|e| matches!(e, Event::Passed { .. }))
            .count();
        let mut tally = Tally::of(&runs);
        tally.swings(&runs, 2);
        println!(
            "== {} どうし\n{tally}\nパス {passes} 回\n{}",
            s.name,
            Choices::of(&runs)
        );
    }
}

/// 台本の下書き。
#[test]
#[ignore = "台本の書き出し"]
fn 対戦を台本に書き出す() {
    println!(
        "{}",
        play(common::npc("expert"), common::npc("greedy"), 1)[0].scenario()
    );
}

/// `scenarios/pass.scn` の元: 入門どうしの対戦のうち、最も早くパスが起きた手順。
#[test]
#[ignore = "台本の書き出し"]
fn 早いパスの手順を探す() {
    let runs = play(common::npc("novice"), common::npc("novice"), 20_000);
    let first = |r: &FuzzRun<Rules>| {
        let i = r
            .events
            .iter()
            .position(|e| matches!(e, Event::Passed { .. }))?;
        Some(
            r.events[..i]
                .iter()
                .filter(|e| matches!(e, Event::Placed { .. }))
                .count(),
        )
    };
    let run = runs
        .iter()
        .filter(|r| first(r).is_some())
        .min_by_key(|r| first(r))
        .unwrap();
    println!("{:?} 手目の後\n{}", first(run), run.scenario());
}

/// 仕様: 10 章(強さの順)
#[test]
fn 強さの段は_1つ下の段に勝ち越す() {
    for pair in ["novice", "casual", "skilled", "expert"].windows(2) {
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
        let got = score(&play(high, low, GAMES), "black_win")
            + score(&play(low, high, GAMES), "white_win");
        assert!(
            got > GAMES as u32 * 2,
            "{} 対 {}: {got} 点",
            high.name,
            low.name
        );
    }
}
