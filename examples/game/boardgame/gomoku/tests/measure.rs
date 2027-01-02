//! 遊び手の計測。重いので `#[ignore]`。結果の数値は NOTES に書く。
//!
//! ```text
//! cargo test -p game-boardgame-gomoku --release --test measure -- --ignored --nocapture
//! ```

mod common;

use std::time::Instant;

use game_boardgame_gomoku::bot::{Style, ROSTER};
use game_boardgame_gomoku::gomoku::rules::{Command, Rules};
use game_boardgame_gomoku::gomoku::{Gomoku, Rule, Side};
use omochabox::{Arg, Rng};
use omochabox_bot::{ask, Npc};
use omochabox_runtime::testing::{parallel, Fixed, Fuzz, FuzzRun, Matchup, Seats, Tally};

fn play(rule: Rule, black: Npc<Style>, white: Npc<Style>, seeds: u64) -> Vec<FuzzRun<Rules>> {
    parallel(1..=seeds, 0, |seeds| {
        Fuzz::<Rules>::new()
            .seeds(seeds)
            .steps(230)
            .no_steps()
            .policy(
                Fixed::new([Command::Start { rule }])
                    .then(Seats::new().bot(Side::Black, black).bot(Side::White, white)),
            )
            .stop_on_finished()
            .determinism(false)
            .run()
    })
}

#[test]
#[ignore = "計測(--release で)"]
fn 遊び手の総当たり表() {
    let names: Vec<&str> = ROSTER.iter().map(|n| n.name).collect();
    for &rule in Rule::ALL {
        let table = Matchup::play(&names, |b, w| {
            play(rule, ROSTER[b], ROSTER[w], 40)
                .iter()
                .map(|r| omochabox_runtime::testing::Side::of(r, "black", "white"))
                .collect::<Vec<_>>()
        });
        println!("== {rule}\n{table}");
        for s in ["skilled", "expert"].map(common::npc) {
            println!("{} どうし\n{}", s.name, Tally::of(&play(rule, s, s, 100)));
        }
    }
}

#[test]
#[ignore = "計測(--release で)"]
// 時間は画面に出すだけで、ルールには渡さない
#[allow(clippy::disallowed_methods)]
fn 一手にかかる時間() {
    let (mut longest, mut total, mut moves) = (0, 0, 0);
    for run in play(
        Rule::Renju,
        common::npc("expert"),
        common::npc("expert"),
        10,
    ) {
        let mut s = Gomoku::default();
        for (_, c) in &run.commands {
            let start = Instant::now();
            ask::<Rules>(&mut common::npc("expert"), &mut Rng::new(1), &s, &s.turn);
            let t = start.elapsed().as_millis();
            (longest, total, moves) = (longest.max(t), total + t, moves + 1);
            s = <Rules as omochabox::RuleSet>::handle(s, c.clone()).state;
        }
    }
    println!("最長 {longest} ms・平均 {} ms", total / moves);
}

/// 台本の下書き。
#[test]
#[ignore = "台本の書き出し"]
fn 対戦を台本に書き出す() {
    println!(
        "{}",
        play(Rule::Renju, common::npc("expert"), common::npc("expert"), 1)[0].scenario()
    );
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
        let got = score(&play(Rule::Free, high, low, GAMES), "black_win")
            + score(&play(Rule::Free, low, high, GAMES), "white_win");
        assert!(
            got > GAMES as u32 * 2,
            "{} 対 {}: {got} 点",
            high.name,
            low.name
        );
    }
}
