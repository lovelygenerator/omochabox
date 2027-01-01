//! テストで共有する操作の生成と遊び手(SPEC 11 章・1.1)。

#![allow(dead_code)]

use omochabox::Arg;
use omochabox_runtime::testing::{Policy, Rng};
use tutorial_errand::battle;
use tutorial_errand::data::{Foe, Item, MAX_POTIONS};
use tutorial_errand::errand::rules::Command;
use tutorial_errand::errand::{Errand, Phase, Quest};
use tutorial_errand::field::{self, Dir, Pos, Tile};

/// 全体のランダムな操作: シーンに合うコマンドを多めに、合わないものも混ぜる(`NotHere` を出す)。
pub fn random(rng: &mut Rng, s: &Errand) -> Command {
    if rng.chance(1, 10) {
        return any(rng);
    }
    match s.phase {
        Phase::Ready | Phase::Finished(_) => Command::Start {
            seed: rng.below(1000),
        },
        Phase::Town => match rng.below(5) {
            0 => Command::Talk,
            1 => Command::Buy {
                item: rng.pick(Item::ALL),
            },
            2 => Command::Rest,
            _ => Command::GoOut,
        },
        Phase::Field { .. } => {
            if rng.chance(1, 12) {
                Command::Potion
            } else {
                Command::Walk {
                    dir: rng.pick(Dir::ALL),
                }
            }
        }
        Phase::Battle { .. } => match rng.below(6) {
            0 => Command::Defend,
            1 => Command::Potion,
            2 => Command::Run,
            _ => Command::Attack,
        },
    }
}

fn any(rng: &mut Rng) -> Command {
    match rng.below(9) {
        0 => Command::Start {
            seed: rng.below(1000),
        },
        1 => Command::Talk,
        2 => Command::Buy {
            item: rng.pick(Item::ALL),
        },
        3 => Command::Rest,
        4 => Command::GoOut,
        5 => Command::Walk {
            dir: rng.pick(Dir::ALL),
        },
        6 => Command::Potion,
        7 => Command::Defend,
        _ => Command::Run,
    }
}

/// 戦闘だけのランダムな操作(`begin` の後に4つのコマンド)。
pub fn random_battle(rng: &mut Rng, _: &battle::Battle) -> battle::rules::Command {
    use battle::rules::Command as C;
    match rng.below(6) {
        0 => C::Defend,
        1 => C::Potion,
        2 => C::Run,
        _ => C::Attack,
    }
}

/// 森の中の最短の道の最初の一歩(幅優先。着けなければ `None`)。`goal` は入口やヌシのマスでもよい。
pub fn first_step(from: Pos, goal: Pos) -> Option<Dir> {
    let idx = |p: Pos| usize::from(p.y) * usize::from(field::W) + usize::from(p.x);
    let mut first: Vec<Option<Dir>> = vec![None; usize::from(field::W) * usize::from(field::H)];
    let mut seen = vec![false; first.len()];
    let mut queue = std::collections::VecDeque::from([from]);
    seen[idx(from)] = true;
    while let Some(p) = queue.pop_front() {
        if p == goal {
            return first[idx(p)];
        }
        // 入口・ヌシのマスは行き先としてだけ通る(踏むとシーンが変わる)
        if p != from && matches!(field::tile(p), Tile::Town | Tile::Boss) {
            continue;
        }
        for &d in Dir::ALL {
            if let Some((q, _)) = field::step(p, d) {
                if !seen[idx(q)] {
                    seen[idx(q)] = true;
                    first[idx(q)] = first[idx(p)].or(Some(d));
                    queue.push_back(q);
                }
            }
        }
    }
    None
}

/// 頼まれ事を進める遊び手(SPEC 1.1): 村で剣と薬を買い、森で稼ぎ、備えができたらヌシへ。
pub struct Hero {
    /// ヌシへ行くのに要る薬の数
    pub potions_for_boss: u8,
}

impl Hero {
    pub fn new() -> Self {
        Hero {
            potions_for_boss: 2,
        }
    }
}

impl Policy<tutorial_errand::errand::rules::Rules> for Hero {
    fn choose(&mut self, rng: &mut Rng, s: &Errand) -> Option<Command> {
        let h = s.current_hero();
        let ready = h.sword && h.potions >= self.potions_for_boss && h.hp >= 24;
        Some(match &s.phase {
            Phase::Ready => Command::Start {
                seed: rng.below(1000),
            },
            Phase::Finished(_) => return None,
            Phase::Town => {
                if s.quest == Quest::NotAsked || s.quest == Quest::HaveHerb {
                    Command::Talk
                } else if h.hp < 30 && h.gold >= 6 {
                    Command::Rest
                } else if !h.sword && h.gold >= Item::Sword.price() {
                    Command::Buy { item: Item::Sword }
                } else if h.sword && h.potions < MAX_POTIONS && h.gold >= Item::Potion.price() {
                    Command::Buy { item: Item::Potion }
                } else {
                    Command::GoOut
                }
            }
            Phase::Field { at } => {
                let home = field::town_pos();
                if h.hp < 12 && h.potions > 0 && !(s.quest < Quest::HaveHerb && ready) {
                    Command::Potion
                } else {
                    let goal = if s.quest >= Quest::HaveHerb || h.hp < 15 {
                        Some(home)
                    } else if ready {
                        Some(field::boss_pos())
                    } else {
                        None
                    };
                    let dir = match goal.and_then(|g| first_step(*at, g)) {
                        Some(d) => d,
                        // 稼ぐ: 入口とヌシのマスを避けて歩き回る
                        None => {
                            let ok: Vec<Dir> = Dir::ALL
                                .iter()
                                .copied()
                                .filter(|&d| matches!(field::step(*at, d), Some((_, Tile::Grass))))
                                .collect();
                            rng.pick(&ok)
                        }
                    };
                    Command::Walk { dir }
                }
            }
            Phase::Battle { battle, .. } => {
                let b = battle;
                if b.hero.hp <= 12 && b.hero.potions > 0 {
                    Command::Potion
                } else if b.charged {
                    Command::Defend
                } else if b.foe != Foe::Boss && b.hero.hp <= 8 {
                    Command::Run
                } else {
                    Command::Attack
                }
            }
        })
    }
}

/// 戦闘の遊び手(全体の `Hero` と同じ考え): HP が 12 以下なら薬、溜めには防御、それ以外は攻撃。
pub fn fighter(_: &mut Rng, b: &battle::Battle) -> battle::rules::Command {
    use battle::rules::Command as C;
    if b.hero.hp <= 12 && b.hero.potions > 0 {
        C::Potion
    } else if b.charged {
        C::Defend
    } else {
        C::Attack
    }
}
