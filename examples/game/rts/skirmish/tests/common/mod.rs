//! テストで共有する操作の生成と遊び手(SPEC 11・12 章)。

#![allow(dead_code)]

pub use game_rts_skirmish::bot::{Bot, Strategy};
use game_rts_skirmish::skirmish::rules::{Command, Rules};
use game_rts_skirmish::skirmish::{Battlefield, Kind, Team, UnitId, FIELD_H, FIELD_W};
use omochabox::Arg;
use omochabox_runtime::testing::{Policy, Rng};

/// 11 章のランダムな操作: 両方の陣営に `train` を多め、`move` / `attack` をときどき
/// (存在しない id・相手のユニットも混ぜる)、`stop` をまれに。仕込みの `spawn` もまれに。
pub fn random(rng: &mut Rng, s: &Battlefield) -> Command {
    let team = rng.pick(&Team::ALL);
    let unit = UnitId(rng.below(u64::from(s.next_id()) + 2) as u32);
    let x = rng.range(-20, i64::from(FIELD_W) + 20) as i32;
    let y = rng.range(-20, i64::from(FIELD_H) + 20) as i32;
    match rng.below(20) {
        0..=7 => Command::Train {
            team,
            kind: rng.pick(Kind::ALL),
        },
        8..=11 => Command::Move { team, unit, x, y },
        12..=16 => Command::Attack { team, unit, x, y },
        17 | 18 => Command::Stop { team, unit },
        _ => Command::Spawn {
            team,
            kind: rng.pick(Kind::ALL),
            x,
            y,
        },
    }
}

/// コマンドを点対称に映し、陣営を入れ替える(公平さのテスト用)。
/// ユニットの id はそのまま(映した対戦でも、同じ順に作られる前提)。
pub fn mirror(c: &Command) -> Command {
    let flip = |x: i32, y: i32| (FIELD_W - x, FIELD_H - y);
    match *c {
        Command::Train { team, kind } => Command::Train {
            team: team.other(),
            kind,
        },
        Command::Move { team, unit, x, y } => {
            let (x, y) = flip(x, y);
            Command::Move {
                team: team.other(),
                unit,
                x,
                y,
            }
        }
        Command::Attack { team, unit, x, y } => {
            let (x, y) = flip(x, y);
            Command::Attack {
                team: team.other(),
                unit,
                x,
                y,
            }
        }
        Command::Stop { team, unit } => Command::Stop {
            team: team.other(),
            unit,
        },
        Command::Spawn { team, kind, x, y } => {
            let (x, y) = flip(x, y);
            Command::Spawn {
                team: team.other(),
                kind,
                x,
                y,
            }
        }
    }
}

/// 遊び手が考えるのは平均このティック数に1回(人の手の速さに近づける。いつ考えるかを乱数で決めるので、
/// シードごとに対戦が変わる)。
pub const THINK: u64 = 5;

/// 2人の遊び手を1つの遊び手にまとめる(台本・`Fuzz` は1つの入力から両方の陣営を動かす)。
pub struct Match {
    pub bots: [Bot; 2],
}

impl Match {
    pub fn new(red: Strategy, blue: Strategy) -> Self {
        Match {
            bots: [Bot::new(Team::Red, red), Bot::new(Team::Blue, blue)],
        }
    }
}

impl Policy<Rules> for Match {
    fn choose(&mut self, rng: &mut Rng, s: &Battlefield) -> Option<Command> {
        // 先に考える陣営をティックごとに入れ替える(いつも同じ側が先に乱数を引くと、結果が偏る)
        if s.tick().is_multiple_of(2) {
            self.bots
                .iter_mut()
                .find_map(|b| b.decide(rng.chance(1, THINK), s))
        } else {
            self.bots
                .iter_mut()
                .rev()
                .find_map(|b| b.decide(rng.chance(1, THINK), s))
        }
    }

    fn reset(&mut self) {
        for b in &mut self.bots {
            b.reset();
        }
    }
}
