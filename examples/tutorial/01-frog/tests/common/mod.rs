//! テストで共有する遊び手とコマンドの生成(SPEC 11 章)。

#![allow(dead_code)]

use omochabox::Arg;
use omochabox_runtime::testing::{Lookahead, Policy, Rng};
use tutorial_frog::frog::data::NESTS;
use tutorial_frog::frog::rules::{Command, Rules};
use tutorial_frog::frog::{Crossing, Dir, Event, Phase};

/// 11 章のランダムなコマンド。4方向を同じ割合で跳び、ときどき2回目の `start` を混ぜる。
pub fn random(rng: &mut Rng, _: &Crossing) -> Command {
    if rng.chance(1, 40) {
        return Command::Start {
            seed: rng.below(1000),
        };
    }
    Command::Hop {
        dir: rng.pick(Dir::ALL),
    }
}

/// 前を見て安全なら進む遊び手(SPEC 1.1)。
///
/// 候補(跳ぶ4方向と、何もしないで待つ)を、跳んだ後 `look` ティック先まで試し、死なない候補を
/// 好みの順(奥へ → 空いた巣のほうへ → 待つ → 横 → 手前)に選ぶ。どれも死ぬなら待つ。
/// 跳ぶのは1ティックに1回まで(人の手の速さの代わり。コマンドはステップを挟まずに何度でも入るので、
/// `Fuzz::commands_per_step(1)` で上限を付けて使う)。`slip` の割合で、考えずに4方向のどれかへ跳ぶ(うっかり。死因を散らす)。
/// 先読みは `Lookahead::reseeded` で、とんぼの現れる巣(乱数の未来)は見ない。
pub struct Cautious {
    /// 先読みのティック数
    look: u64,
    /// うっかりの割合(分子, 分母)
    slip: (u64, u64),
}

impl Cautious {
    pub fn new() -> Self {
        Cautious {
            look: 3,
            slip: (0, 1),
        }
    }

    /// 先読みのティック数を変える。
    pub fn look(mut self, ticks: u64) -> Self {
        self.look = ticks;
        self
    }

    /// うっかりの割合を変える。
    pub fn slip(mut self, num: u64, den: u64) -> Self {
        self.slip = (num, den);
        self
    }

    /// 1つの候補が `look` ティックの間に死なないか(`None` は待つ)。
    fn safe(&self, s: &Crossing, seed: u64, dir: Option<Dir>) -> bool {
        let mut look = Lookahead::<Rules>::reseeded(s, seed);
        if let Some(dir) = dir {
            look.command(Command::Hop { dir });
        }
        look.steps(self.look);
        !look
            .events()
            .iter()
            .any(|e| matches!(e, Event::Died { .. }))
    }
}

/// 空いた巣のうち一番近いものへの横の向き(真上なら `None`)。
fn toward_nest(s: &Crossing) -> Option<Dir> {
    let x = i16::from(s.frog.x);
    let target = NESTS
        .iter()
        .enumerate()
        .filter(|(n, _)| !s.nests[*n])
        .map(|(_, &nx)| i16::from(nx))
        .min_by_key(|nx| (nx - x).abs())?;
    match target.cmp(&x) {
        std::cmp::Ordering::Less => Some(Dir::Left),
        std::cmp::Ordering::Greater => Some(Dir::Right),
        std::cmp::Ordering::Equal => None,
    }
}

impl Policy<Rules> for Cautious {
    fn choose(&mut self, rng: &mut Rng, s: &Crossing) -> Option<Command> {
        match s.phase {
            Phase::Ready => {
                return Some(Command::Start {
                    seed: rng.below(1000),
                })
            }
            Phase::Finished(_) => return None,
            Phase::Playing => {}
        }
        if rng.chance(self.slip.0, self.slip.1) {
            return Some(Command::Hop {
                dir: rng.pick(Dir::ALL),
            });
        }
        // この手の候補は同じシードで比べる
        let seed = rng.next_u64();
        let side = toward_nest(s);
        let mut order: Vec<Option<Dir>> = vec![Some(Dir::Up)];
        // 川に入ってからは巣のほうへ寄る(10 行目で巣の外に着くと死ぬ)
        if s.frog.y >= 6 {
            order.extend(side.map(Some));
        }
        order.push(None);
        order.extend([Some(Dir::Left), Some(Dir::Right), Some(Dir::Down)]);
        let pick = order.into_iter().find(|&d| self.safe(s, seed, d)).flatten();
        pick.map(|dir| Command::Hop { dir })
    }
}
