//! `Fuzz`・通信・状態遷移図の速さの計測(既定では走らない)。フレームワークの手間が増えていないかを見る。
//!
//! cargo test --release -p omochabox-runtime --test speed -- --ignored --nocapture --test-threads 1
//!
//! 手元の機械の速さに左右されないように(どちらも5回測って最も速い時間で)、同じ操作列をルールだけで回した時間に対する `Fuzz` の時間の
//! 倍率(手間の倍率)を出す。倍率が前に測ったときより大きく増えたら、
//! `Fuzz` の1手あたりの処理(状態の複製・表記の作成など)を見直す。

use std::time::{Duration, Instant};

use omochabox::wire::{Reader, Wire, WireError, Writer};
use omochabox::RuleSet;
use omochabox_runtime::diagram::Diagram;
use omochabox_runtime::net::{Lockstep, Loopback};
use omochabox_runtime::sync::{state_hash, PlayerId};
use omochabox_runtime::testing::{Fuzz, Rng};
use omochabox_runtime::ValueRuntime;

/// 盤の大きさ(状態の複製と `Debug` の表記の重さを、小さなゲームの盤くらいにする)。
const CELLS: usize = 256;
const SEEDS: u64 = 50;
const STEPS: usize = 2_000;

#[derive(Clone, PartialEq, Debug)]
pub struct Board {
    pub cells: Vec<u32>,
    pub turn: u64,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            cells: vec![0; CELLS],
            turn: 0,
        }
    }
}

pub type Outcome = omochabox::Outcome<Board, u32>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn paint(state: Board, cell: u32, color: u32) -> Outcome {
        let mut s = state;
        s.cells[cell as usize % CELLS] = color;
        Outcome::only_event(s, color)
    }

    #[rule(command)]
    pub fn clear(state: Board) -> Outcome {
        Outcome::unchanged(Board {
            turn: state.turn,
            ..Board::default()
        })
    }

    #[rule(on_step, order = 1)]
    pub fn fade(state: Board) -> Outcome {
        let mut s = state;
        for c in &mut s.cells {
            *c = c.saturating_sub(1);
        }
        Outcome::unchanged(s)
    }

    #[rule(on_step, order = 2)]
    pub fn spread(state: Board) -> Outcome {
        let mut s = state;
        let first = s.cells[0];
        s.cells.rotate_left(1);
        s.cells[CELLS - 1] = first;
        Outcome::unchanged(s)
    }

    #[rule(on_step, order = 3)]
    pub fn tick(state: Board) -> Outcome {
        let mut s = state;
        s.turn += 1;
        Outcome::only_event(s, 0)
    }
}

use rules::{Command, Rules};

fn random(rng: &mut Rng, _: &Board) -> Command {
    if rng.below(20) == 0 {
        Command::Clear
    } else {
        Command::Paint {
            cell: rng.below(CELLS as u64) as u32,
            color: rng.below(9) as u32 + 1,
        }
    }
}

fn check(_: &Board, after: &Board, _: &[u32]) -> Result<(), String> {
    if after.cells.len() == CELLS {
        Ok(())
    } else {
        Err("盤の大きさが変わった".into())
    }
}

/// 同じ数の操作(コマンドとステップが半々)を、ルールだけで回す時間。比べる基準。
fn bare() -> Duration {
    let started = Instant::now();
    for seed in 1..=SEEDS {
        let mut rng = Rng::new(seed);
        let mut state = Board::default();
        for _ in 0..STEPS {
            let out = if rng.chance(1, 2) {
                let command = random(&mut rng, &state);
                Rules::handle(state, command)
            } else {
                Rules::step(state)
            };
            std::hint::black_box(&out.events);
            state = out.state;
        }
    }
    started.elapsed()
}

/// 揺れを抑えるため、何回か測って最も速い時間を使う。
const REPEAT: usize = 5;

fn fastest(mut run: impl FnMut() -> Duration) -> Duration {
    (0..REPEAT).map(|_| run()).min().expect("REPEAT は 1 以上")
}

/// `Fuzz` の時間と、基準に対する倍率を出す。
fn measure(name: &str, mut run: impl FnMut()) {
    let base = fastest(bare);
    let took = fastest(|| {
        let started = Instant::now();
        run();
        started.elapsed()
    });
    let ops = SEEDS * STEPS as u64;
    let ratio = took.as_secs_f64() / base.as_secs_f64().max(1e-9);
    println!(
        "{name}: {ops} 手 {:.1} ms(1手 {:.2} µs)/ ルールだけ {:.1} ms / 手間の倍率 {ratio:.1}",
        took.as_secs_f64() * 1e3,
        took.as_secs_f64() * 1e6 / ops as f64,
        base.as_secs_f64() * 1e3,
    );
}

fn fuzz<'a>() -> Fuzz<'a, Rules> {
    Fuzz::<Rules>::new()
        .seeds(1..=SEEDS)
        .steps(STEPS)
        .command(random)
        .check(check)
}

#[test]
#[ignore]
fn fuzz_の速さ() {
    measure(
        "既定(決定論の二度流し・往復・ルールごとの検査)",
        || {
            fuzz().run();
        },
    );
    measure(
        "ステップごとの検査(check_each_rule(false))",
        || {
            fuzz().check_each_rule(false).run();
        },
    );
    measure("計測向け(二度流し・往復なし)", || {
        fuzz().determinism(false).round_trip(false).run();
    });
    measure("計測向け + 到達数(reach)", || {
        fuzz()
            .determinism(false)
            .round_trip(false)
            .reach(|s| format!("{s:?}"))
            .run();
    });
}

impl Wire for Board {
    fn encode(&self, w: &mut Writer) {
        self.cells.encode(w);
        self.turn.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Board {
            cells: Wire::decode(r)?,
            turn: Wire::decode(r)?,
        })
    }
}

/// `count` 回分の処理 `run` の時間を、1回あたりで出す。
fn each(name: &str, count: u32, mut run: impl FnMut()) {
    let took = fastest(|| {
        let started = Instant::now();
        run();
        started.elapsed()
    });
    println!(
        "{name}: {count} 回 {:.1} ms(1回 {:.2} µs)",
        took.as_secs_f64() * 1e3,
        took.as_secs_f64() * 1e6 / f64::from(count),
    );
}

#[test]
#[ignore]
fn 通信の速さ() {
    let mut rng = Rng::new(1);
    let board = Board {
        cells: (0..CELLS).map(|_| rng.below(1_000) as u32).collect(),
        turn: 1,
    };
    each("状態のハッシュ(state_hash)", 10_000, || {
        for _ in 0..10_000 {
            std::hint::black_box(state_hash(std::hint::black_box(&board)));
        }
    });
    let line = board.to_line();
    each("書き出し(Wire::to_line)", 10_000, || {
        for _ in 0..10_000 {
            std::hint::black_box(std::hint::black_box(&board).to_line());
        }
    });
    each("読み戻し(Wire::from_line)", 10_000, || {
        for _ in 0..10_000 {
            std::hint::black_box(Board::from_line(std::hint::black_box(&line)).is_ok());
        }
    });
    // 1ティックごとにずれを確かめる2人(ティック数を倍にしたとき、1回あたりが増えないこと)
    for ticks in [2_000, 4_000] {
        each(
            "ロックステップの1ティック(2人・desync つき)",
            ticks,
            || {
                lockstep(ticks);
            },
        );
    }
}

fn lockstep(ticks: u32) {
    let ids = [PlayerId(1), PlayerId(2)];
    let mut peers: Vec<_> = Loopback::group(2)
        .into_iter()
        .zip(ids)
        .map(|(net, me)| {
            Lockstep::<Rules, _, _>::new(ValueRuntime::<Rules>::default(), net, me, &ids)
        })
        .collect();
    for _ in 0..ticks {
        for p in &mut peers {
            p.end_turn();
        }
        for p in &mut peers {
            assert!(p.poll().is_empty());
            assert!(p.try_advance().is_some());
        }
        for p in &mut peers {
            assert!(p.poll().is_empty());
            assert_eq!(p.desync(), None);
        }
    }
}

/// 数を1つ持つだけの状態(図の状態と遷移の数を増やすため)。
#[omochabox::rules]
pub mod counter {
    #[rule(command)]
    pub fn add(state: u32, by: u32) -> omochabox::Outcome<u32, ()> {
        omochabox::Outcome::unchanged((state + by) % 2_000)
    }
}

#[test]
#[ignore]
fn 状態遷移図の速さ() {
    each("状態遷移図(2,000 状態・8,000 遷移)", 1, || {
        let text = Diagram::<counter::Rules>::new()
            .start(0)
            .commands((1..=4).map(|by| counter::Command::Add { by }))
            .steps(false)
            .max_states(3_000)
            .mermaid();
        std::hint::black_box(text);
    });
}
