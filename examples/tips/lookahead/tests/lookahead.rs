//! 先読みする遊び手を2通りで書き、当てた回数を比べる。
//! `cargo test -p tip-lookahead -- --nocapture`

use coin::rules::{Command, Rules};
use coin::{Coin, Event, Side};
use omochabox::Arg;
use omochabox_runtime::testing::{Fuzz, FuzzRun, Lookahead, Policy, Rng, Tally};

/// 次の目を試して、当たるほうに賭ける遊び手。`fair` なら乱数を差し替えて試す。
struct Peek {
    fair: bool,
}

impl Policy<Rules> for Peek {
    fn choose(&mut self, rng: &mut Rng, s: &Coin) -> Option<Command> {
        if !s.started {
            return Some(Command::Start {
                seed: rng.below(1000),
            });
        }
        if s.bet.is_some() {
            return None; // 賭けた。1ステップ進めて投げる
        }
        // 1手の候補どうしは同じシードで比べる
        let seed = rng.next_u64();
        for &side in Side::ALL {
            let mut look = if self.fair {
                Lookahead::<Rules>::reseeded(s, seed) // 乱数を入れ替えた写し(未来は見えない)
            } else {
                Lookahead::<Rules>::new(s) // 乱数ごと複製した写し(未来が見える)
            };
            look.command(Command::Bet { side }).step();
            if look
                .events()
                .iter()
                .any(|e| matches!(e, Event::Flipped { won: true, .. }))
            {
                return Some(Command::Bet { side });
            }
        }
        Some(Command::Bet { side: Side::Heads })
    }
}

fn play(fair: bool) -> Vec<FuzzRun<Rules>> {
    Fuzz::<Rules>::new()
        .seeds(0..100)
        .steps(200)
        .stop_on_finished()
        .policy(Peek { fair })
        .run()
}

fn mean_wins(runs: &[FuzzRun<Rules>]) -> i64 {
    let tally = Tally::of(runs);
    println!("{tally}");
    tally.stats("wins").expect("wins がある").mean
}

#[test]
fn 乱数ごと複製すると未来が見えて全部当たる() {
    let runs = play(false);
    assert!(runs
        .iter()
        .all(|r| r.status.as_ref().unwrap().attribute("wins")
            == Some(&omochabox::AttrValue::Int(20))));
}

#[test]
fn 乱数を差し替えると当たりは半分ほどになる() {
    let mean = mean_wins(&play(true));
    assert!((7..=13).contains(&mean), "{mean}");
}
