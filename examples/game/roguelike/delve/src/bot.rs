//! 慎重に探索する遊び手(`Delver`)。ルールではなく、ルールの外からプレイヤーを動かす純粋な関数。
//! テスト(`tests/common`)と画面(`view/` の自動で進める機能)が使う。プレイヤーの見え方(`View`)だけを読む。
//!
//! 考え方: 階を一通り歩いてアイテムと経験値を集めてから降りる。強い装備に替え、知らない薬と巻物は
//! 敵のいないときに試して識別する。危なければ回復・眠り・遅らせを使い、手がなければ階段へ逃げる。

use std::collections::VecDeque;

use crate::delve::data::{Category, Dir, ItemKind, Map, MonsterKind, Pos, Tile};
use crate::delve::rules::Command;
use crate::delve::{ItemView, MonsterView, View};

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

/// 記憶の上の最短路で、`goal` を満たす最も近いマスへの (最初の1歩, 歩数)。敵のいるマスは通らない。
fn first_step(v: &View, goal: impl Fn(Pos) -> bool) -> Option<(Dir, u32)> {
    let start = v.player;
    let mut first: Map<Option<(Dir, u32)>> = Map::filled(None);
    let mut seen = Map::filled(false);
    seen[start] = true;
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        if p != start && goal(p) {
            return first[p];
        }
        for d in Dir::ALL {
            let q = p.step(d);
            if q.inside()
                && !seen[q]
                && walkable(v, q)
                && corner_ok(v, p, d)
                && !v.monsters.iter().any(|m| m.pos == q)
            {
                seen[q] = true;
                first[q] = match first[p] {
                    None => Some((d, 1)),
                    Some((d0, n)) => Some((d0, n + 1)),
                };
                queue.push_back(q);
            }
        }
    }
    None
}

/// `to` が `from` から8方向のまっすぐな線の上(10マス以内)にあれば、その方向。
fn line_dir(from: Pos, to: Pos) -> Option<Dir> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    if (dx == 0 && dy == 0) || !(dx == 0 || dy == 0 || dx.abs() == dy.abs()) {
        return None;
    }
    if dx.abs().max(dy.abs()) > 10 {
        return None;
    }
    let d = (dx.signum(), dy.signum());
    Dir::ALL.into_iter().find(|dir| dir.delta() == d)
}

/// 手ごわい敵(重い一撃・速い・硬い)。
fn dangerous(kind: MonsterKind) -> bool {
    matches!(
        kind,
        MonsterKind::Drake | MonsterKind::Tortoise | MonsterKind::Gale | MonsterKind::Spearman
    )
}

fn slot(i: usize) -> u8 {
    i as u8 + 1
}

/// 持ち物の中で条件に合う最初の番号(1 始まり)。
fn find(v: &View, f: impl Fn(&ItemView) -> bool) -> Option<u8> {
    v.inventory.iter().position(f).map(slot)
}

fn is(kind: ItemKind) -> impl Fn(&ItemView) -> bool {
    move |iv| iv.item.is_some_and(|i| i.kind == kind)
}

/// 装備の強さ(識別しているときだけ。基本値 + 強化値)。
fn strength(iv: &ItemView) -> Option<i32> {
    iv.item.map(|i| i.kind.def().value + i32::from(i.plus))
}

/// 慎重に探索する遊び手。今いる階と、その階に着いたターンを覚えている。
#[derive(Default)]
pub struct Delver {
    floor: u8,
    arrived: u32,
}

/// 1つの階を歩き回るターン数の目安。過ぎたら、まだ見ていない所があっても階段へ向かう。
const FLOOR_BUDGET: u32 = 250;

impl Delver {
    /// 見え方から次のコマンドを選ぶ。開始前・終わった後は `None`。
    pub fn decide(&mut self, v: &View) -> Option<Command> {
        if !v.started || v.finished.is_some() {
            return None;
        }
        if v.floor != self.floor {
            self.floor = v.floor;
            self.arrived = v.turn;
        }
        let pp = v.player;
        let low = v.hp * 2 < v.max_hp;
        let adjacent: Vec<(Dir, &MonsterView)> = Dir::ALL
            .into_iter()
            .filter_map(|d| {
                v.monsters
                    .iter()
                    .find(|m| m.pos == pp.step(d) && !m.asleep)
                    .filter(|_| corner_ok(v, pp, d))
                    .map(|m| (d, m))
            })
            .collect();
        let awake: Vec<&MonsterView> = v.monsters.iter().filter(|m| !m.asleep).collect();

        // 1. 危ない: 回復薬 → 知らない薬(回復かもしれない)
        if low && !awake.is_empty() {
            if let Some(s) = find(v, is(ItemKind::Heal)) {
                return Some(Command::Use { slot: s });
            }
        }
        // 2. 手ごわい敵が隣にいて体力が少ないなら、眠りの巻物・遅らせと入れ替え・押し返しの杖
        if let Some((d, m)) = adjacent.first() {
            if dangerous(m.kind) && v.hp * 3 < v.max_hp * 2 {
                if let Some(s) = find(v, is(ItemKind::Slumber)) {
                    return Some(Command::Use { slot: s });
                }
                for staff in [ItemKind::Blow, ItemKind::Slow] {
                    if let Some(s) = find(v, |iv| {
                        is(staff)(iv) && iv.item.is_some_and(|i| i.charges > 0)
                    }) {
                        return Some(Command::Zap { slot: s, dir: *d });
                    }
                }
            }
            if low {
                if let Some(s) = find(v, |iv| iv.category == Category::Potion && iv.item.is_none())
                {
                    return Some(Command::Use { slot: s });
                }
            }
            // 3. 隣の敵を攻撃(体力の少ないほうから)
            let (d, _) = adjacent
                .iter()
                .min_by_key(|(_, m)| m.hp)
                .copied()
                .unwrap_or((*d, m));
            return Some(Command::Move { dir: d });
        }
        // 4. 離れた敵: 石を投げる・知らない杖を振って識別する
        for m in &awake {
            if let Some(d) = line_dir(pp, m.pos) {
                let dist = (m.pos.x - pp.x).abs().max((m.pos.y - pp.y).abs());
                if dist >= 2 {
                    if let Some(s) = find(v, |iv| iv.category == Category::Stone) {
                        return Some(Command::Throw { slot: s, dir: d });
                    }
                    if let Some(s) =
                        find(v, |iv| iv.category == Category::Staff && iv.item.is_none())
                    {
                        return Some(Command::Zap { slot: s, dir: d });
                    }
                }
            }
        }
        // 5. 腹ぐあいが少なければ食べる
        if v.satiety < 25 {
            if let Some(s) = find(v, |iv| iv.category == Category::Food) {
                return Some(Command::Use { slot: s });
            }
        }
        let calm = awake.is_empty();
        if calm {
            // 6. 強い装備に替える
            for cat in [Category::Weapon, Category::Shield] {
                let worn = v
                    .inventory
                    .iter()
                    .find(|iv| iv.category == cat && iv.equipped)
                    .and_then(strength)
                    .unwrap_or(-1);
                let best = v
                    .inventory
                    .iter()
                    .enumerate()
                    .filter(|(_, iv)| iv.category == cat && !iv.equipped)
                    .filter_map(|(i, iv)| strength(iv).map(|s| (s, i)))
                    .max();
                if let Some((s, i)) = best {
                    if s > worn {
                        return Some(Command::Equip { slot: slot(i) });
                    }
                }
            }
            // 7. 祝いの巻物は装備してから読む
            if v.inventory.iter().any(|iv| iv.equipped) {
                if let Some(s) = find(v, is(ItemKind::Bless)) {
                    return Some(Command::Use { slot: s });
                }
            }
            if let Some(s) = find(v, is(ItemKind::Power)) {
                return Some(Command::Use { slot: s });
            }
            // 8. 識別の巻物があれば使い、なければ知らない巻物・薬を試す(体力が満ちているとき)
            let unknown = |iv: &ItemView| {
                matches!(iv.category, Category::Potion | Category::Scroll) && iv.item.is_none()
            };
            if v.inventory.iter().any(unknown) {
                if let Some(s) = find(v, is(ItemKind::Identify)) {
                    return Some(Command::Use { slot: s });
                }
                if v.hp == v.max_hp {
                    if let Some(s) =
                        find(v, |iv| iv.category == Category::Scroll && iv.item.is_none())
                    {
                        return Some(Command::Use { slot: s });
                    }
                    if let Some(s) =
                        find(v, |iv| iv.category == Category::Potion && iv.item.is_none())
                    {
                        return Some(Command::Use { slot: s });
                    }
                }
            }
            // 9. 体力が減っていれば、その場で待って戻す(腹ぐあいに余裕があるとき)
            if v.hp * 3 < v.max_hp * 2 && v.satiety > 40 {
                return Some(Command::Wait);
            }
        }
        // 10. 体力が少なく手がなければ、階段へ逃げる
        let stairs = |p: Pos| v.tile(p) == Some(Tile::Stairs);
        if low && !calm {
            if stairs(pp) {
                return Some(Command::Descend);
            }
            if let Some((d, _)) = first_step(v, stairs) {
                return Some(Command::Move { dir: d });
            }
        }
        // 11. 近くの床のアイテムを拾う
        let item_at = |p: Pos| v.items.iter().any(|(q, _)| *q == p);
        if v.inventory.len() < 20 {
            if let Some((d, n)) = first_step(v, item_at) {
                if n <= 12 {
                    return Some(Command::Move { dir: d });
                }
            }
        }
        // 12. 階を一通り歩く(目安のターンまで)
        let budget = v.turn.saturating_sub(self.arrived) < FLOOR_BUDGET && v.satiety > 30;
        let frontier = |p: Pos| {
            Dir::ALL
                .iter()
                .any(|&d| p.step(d).inside() && v.tile(p.step(d)).is_none())
        };
        if budget {
            if let Some((d, _)) = first_step(v, frontier) {
                return Some(Command::Move { dir: d });
            }
        }
        // 13. 降りる
        if stairs(pp) {
            return Some(Command::Descend);
        }
        if let Some((d, _)) = first_step(v, stairs) {
            return Some(Command::Move { dir: d });
        }
        if let Some((d, _)) = first_step(v, frontier) {
            return Some(Command::Move { dir: d });
        }
        Some(Command::Wait)
    }
}
