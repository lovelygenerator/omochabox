//! テストで共有する操作の生成と遊び手(SPEC 11 章)。

#![allow(dead_code)]

use omochabox::Arg;
use omochabox_runtime::testing::{Policy, Rng};
use tutorial_paint::paint::rules::{Command, Rules};
use tutorial_paint::paint::{Cell, Dir, Paint, Phase, Pos, Seat};

/// 11 章のランダムな操作: 両方の席に `steer` を多めに、`dash` をときどき、2回目の `start` をまれに。
pub fn random(rng: &mut Rng, _: &Paint) -> Command {
    let seat = rng.pick(&Seat::BOTH);
    match rng.below(20) {
        0 => Command::Start {
            seed: rng.below(100),
        },
        1..=3 => Command::Dash { seat },
        _ => Command::Steer {
            seat,
            dir: rng.pick(Dir::ALL),
        },
    }
}

/// コマンドを点対称に映し、席を入れ替える(公平さのテスト用)。
pub fn mirror(c: &Command) -> Command {
    match *c {
        Command::Start { seed } => Command::Start { seed },
        Command::Steer { seat, dir } => Command::Steer {
            seat: seat.other(),
            dir: dir.opposite(),
        },
        Command::Dash { seat } => Command::Dash { seat: seat.other() },
    }
}

/// マスの値(塗る得): 空き 3・相手の色 2・自分の色 0。進めないなら `None`。
fn worth(s: &Paint, seat: Seat, p: Option<Pos>) -> Option<i32> {
    let p = p?;
    // 相手のいるマスと、相手が次に入ろうとしているマスは避ける(正面でぶつかり続けないように)
    let o = s.brush(seat.other());
    if o.at == p || o.at.step(o.next_dir) == Some(p) {
        return None;
    }
    match s.cell(p) {
        Cell::Rock => None,
        Cell::Empty => Some(3),
        Cell::Painted(o) if o == seat => Some(0),
        Cell::Painted(_) => Some(2),
    }
}

/// その向きにまっすぐ `n` マス進んだときの得(岩・壁の手前まで)。
fn ray(s: &Paint, seat: Seat, dir: Dir, n: usize) -> i32 {
    let mut p = s.brush(seat).at;
    let mut total = 0;
    for k in 0..n {
        match worth(s, seat, p.step(dir)) {
            Some(v) => {
                // 近いマスほど重い
                total += v * (n - k) as i32;
                p = p.step(dir).expect("worth が確かめた");
            }
            None => {
                if k == 0 {
                    return -100;
                }
                break;
            }
        }
    }
    total
}

/// まっすぐ先を見て塗る得の多い向きへ進む遊び手(1つの席)。
/// 1ティックに出すのは1手まで(`Fuzz::commands_per_step(1)` と同じ数え方)。同点は乱数で選ぶ。
pub struct Painter {
    pub seat: Seat,
    /// 先を見るマス数
    pub reach: usize,
    /// ダッシュを使うか
    pub dash: bool,
    last: Option<u32>,
}

impl Painter {
    pub fn new(seat: Seat) -> Self {
        Painter {
            seat,
            reach: 5,
            dash: true,
            last: None,
        }
    }

    /// 次のコマンド(出さないなら `None`)。
    pub fn decide(&mut self, rng: &mut Rng, s: &Paint) -> Option<Command> {
        if s.phase != Phase::Playing || self.last == Some(s.tick) {
            return None;
        }
        let b = s.brush(self.seat);
        let mut best: Vec<Dir> = Vec::new();
        let mut best_score = i32::MIN;
        for &d in Dir::ALL {
            let score = ray(s, self.seat, d, self.reach);
            if score > best_score {
                best_score = score;
                best = vec![d];
            } else if score == best_score {
                best.push(d);
            }
        }
        let want = if best.contains(&b.next_dir) {
            b.next_dir
        } else {
            rng.pick(&best)
        };
        let command = if want != b.next_dir {
            Command::Steer {
                seat: self.seat,
                dir: want,
            }
        } else if self.dash && b.dash == 0 && b.cooldown == 0 && best_score >= 40 {
            Command::Dash { seat: self.seat }
        } else {
            return None;
        };
        self.last = Some(s.tick);
        Some(command)
    }

    pub fn reset(&mut self) {
        self.last = None;
    }
}

/// 2人の遊び手を1つの遊び手にまとめる(台本・`Fuzz` は1つの入力から両方の席を動かす)。
pub struct Match {
    pub players: [Painter; 2],
}

impl Match {
    pub fn new() -> Self {
        Match {
            players: [Painter::new(Seat::P1), Painter::new(Seat::P2)],
        }
    }
}

impl Policy<Rules> for Match {
    fn choose(&mut self, rng: &mut Rng, s: &Paint) -> Option<Command> {
        match s.phase {
            Phase::Ready => Some(Command::Start {
                seed: rng.below(1000),
            }),
            Phase::Finished => None,
            Phase::Playing => self.players.iter_mut().find_map(|p| p.decide(rng, s)),
        }
    }

    fn reset(&mut self) {
        for p in &mut self.players {
            p.reset();
        }
    }
}
