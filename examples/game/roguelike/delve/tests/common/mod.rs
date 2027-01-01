//! テストで共有する遊び手(SPEC 11 章)。どちらも `view(state, Some(Role::Player))` だけを見る。

#![allow(dead_code)]

use std::collections::VecDeque;

use game_roguelike_delve::delve::data::{Category, Dir, ItemKind, Map, Pos, Tile};
use game_roguelike_delve::delve::rules::{Command, Rules};
use game_roguelike_delve::delve::{view, Dungeon, Role, View};
use omochabox_runtime::testing::{Policy, Rng};

fn walkable(v: &View, p: Pos) -> bool {
    matches!(v.tile(p), Some(t) if t != Tile::Wall)
}

/// 記憶の上での角抜け禁止(記憶にないマスは壁とみなす)。
fn corner_ok(v: &View, from: Pos, d: Dir) -> bool {
    if !d.diagonal() {
        return true;
    }
    let (dx, dy) = d.delta();
    walkable(v, Pos::new(from.x + dx, from.y)) && walkable(v, Pos::new(from.x, from.y + dy))
}

/// 記憶の上の最短路で、`goal` を満たす最も近いマスへの最初の1歩(同点は方向の順)。
fn first_step(v: &View, goal: impl Fn(Pos) -> bool) -> Option<Dir> {
    let start = v.player;
    let mut first: Map<Option<Dir>> = Map::filled(None);
    let mut seen = Map::filled(false);
    seen[start] = true;
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        if p != start && goal(p) {
            return first[p];
        }
        for d in Dir::ALL {
            let q = p.step(d);
            if q.inside() && !seen[q] && walkable(v, q) && corner_ok(v, p, d) {
                seen[q] = true;
                first[q] = if p == start { Some(d) } else { first[p] };
                queue.push_back(q);
            }
        }
    }
    None
}

fn slot_of(v: &View, pick: impl Fn(Option<ItemKind>, Category) -> bool) -> Option<u8> {
    v.inventory
        .iter()
        .position(|iv| pick(iv.item.map(|i| i.kind), iv.category))
        .map(|i| i as u8 + 1)
}

/// 探索する遊び手 `Explorer`(SPEC 11 章)。
pub struct Explorer;

impl Explorer {
    /// 見え方から次のコマンドを選ぶ。開始前なら `None`。
    pub fn choose_view(v: &View) -> Option<Command> {
        if !v.started {
            return None;
        }
        let pp = v.player;
        // 1. 隣に敵
        for d in Dir::ALL {
            if v.monsters.iter().any(|m| m.pos == pp.step(d)) && corner_ok(v, pp, d) {
                return Some(Command::Move { dir: d });
            }
        }
        // 2. HP が 1/3 未満で、識別済みの回復薬
        if v.hp * 3 < v.max_hp {
            if let Some(slot) = slot_of(v, |k, _| k == Some(ItemKind::Heal)) {
                return Some(Command::Use { slot });
            }
        }
        // 3. 腹ぐあい 20 未満で食料
        if v.satiety < 20 {
            if let Some(slot) = slot_of(v, |_, c| c == Category::Food) {
                return Some(Command::Use { slot });
            }
        }
        // 4. 階段の上
        if v.tile(pp) == Some(Tile::Stairs) {
            return Some(Command::Descend);
        }
        // 5. 記憶に階段
        if let Some(d) = first_step(v, |p| v.tile(p) == Some(Tile::Stairs)) {
            return Some(Command::Move { dir: d });
        }
        // 6. 記憶していないマスに接するマス
        let frontier = |p: Pos| {
            Dir::ALL
                .iter()
                .any(|&d| p.step(d).inside() && v.tile(p.step(d)).is_none())
        };
        if let Some(d) = first_step(v, frontier) {
            return Some(Command::Move { dir: d });
        }
        // 7. 待つ
        Some(Command::Wait)
    }
}

impl Policy<Rules> for Explorer {
    fn choose(&mut self, rng: &mut Rng, state: &Dungeon) -> Option<Command> {
        let v = view(state, Some(Role::Player));
        match Explorer::choose_view(&v) {
            Some(c) => Some(c),
            None => Some(Command::Start {
                seed: rng.next_u64(),
            }),
        }
    }
}

/// ランダムな遊び手(SPEC 11 章の重み)。仕込みは出さない。
pub fn random(rng: &mut Rng, state: &Dungeon) -> Command {
    let v = view(state, Some(Role::Player));
    if !v.started {
        return Command::Start {
            seed: rng.next_u64(),
        };
    }
    let n = v.inventory.len().max(1) as u64;
    let slot = 1 + rng.below(n) as u8;
    let dir = Dir::ALL[rng.index(8)];
    match rng.below(100) {
        0..=49 => Command::Move { dir },
        50..=54 => Command::Wait,
        55..=59 => Command::Descend,
        60..=69 => Command::Use { slot },
        70..=74 => Command::Zap { slot, dir },
        75..=79 => Command::Throw { slot, dir },
        80..=84 => Command::Drop { slot },
        85..=89 => Command::Equip { slot },
        _ => {
            // 無効な操作(持ち物の範囲外の番号・開始済みの start など)
            let bad = 21 + rng.below(10) as u8;
            match rng.below(6) {
                0 => Command::Use { slot: bad },
                1 => Command::Zap { slot: 0, dir },
                2 => Command::Throw { slot: bad, dir },
                3 => Command::Drop { slot: bad },
                4 => Command::Equip { slot: 0 },
                _ => Command::Start { seed: 1 },
            }
        }
    }
}

/// 慎重に探索する遊び手(`bot::Delver`)の包み。開始前は乱数のシードで始める。
#[derive(Default)]
pub struct Careful(game_roguelike_delve::bot::Delver);

impl Policy<Rules> for Careful {
    fn reset(&mut self) {
        self.0 = Default::default();
    }

    fn choose(&mut self, rng: &mut Rng, state: &Dungeon) -> Option<Command> {
        let v = view(state, Some(Role::Player));
        if !v.started {
            return Some(Command::Start {
                seed: rng.next_u64(),
            });
        }
        self.0.decide(&v)
    }
}
