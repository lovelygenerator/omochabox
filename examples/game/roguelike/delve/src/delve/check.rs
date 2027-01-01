//! 不変条件(SPEC 11 章)。テストの `Fuzz::check` から呼ぶ。状態の項目は公開しないので、ここに置く。

use std::collections::VecDeque;

use super::data::{Category, Dir, Map, Pos, Tile, H, LAST_FLOOR, MAX_INVENTORY, W};
use super::gen::Level;
use super::view::{view, Role};
use super::{Arrangement, Dungeon, Event, Sleep};

macro_rules! ensure {
    ($cond:expr, $($arg:tt)*) => {
        if !$cond {
            return Err(format!($($arg)*));
        }
    };
}

/// 1コマンドの前後で、I-01〜I-08・I-10・I-13・I-15 を確かめる。
pub fn check(before: &Dungeon, after: &Dungeon, events: &[Event]) -> Result<(), String> {
    if !after.started {
        return Ok(());
    }
    let p = &after.player;
    let done = after.finished.is_some();

    // I-01
    ensure!(p.hp <= p.max_hp, "I-01: HP {} > 最大 {}", p.hp, p.max_hp);
    ensure!(done || p.hp >= 1, "I-01: 終了していないのに HP {}", p.hp);
    for m in &after.monsters {
        let max = m.kind.def().hp;
        ensure!(
            (1..=max).contains(&m.hp),
            "I-01: m{} の HP {} が 1〜{max} の外",
            m.id,
            m.hp
        );
    }

    // I-02
    let mut units: Vec<Pos> = after.monsters.iter().map(|m| m.pos).collect();
    units.push(p.pos);
    for &u in &units {
        ensure!(
            u.inside() && after.tile(u) != Tile::Wall,
            "I-02: 個体が {u} にいる"
        );
    }
    let mut sorted = units.clone();
    sorted.sort();
    sorted.dedup();
    ensure!(sorted.len() == units.len(), "I-02: 1マスに個体が2つ以上");
    ensure!(
        after.monsters.windows(2).all(|w| w[0].id < w[1].id),
        "I-02: 敵が id 昇順でない"
    );

    // I-03
    let mut spots: Vec<Pos> = after.items.iter().map(|(q, _)| *q).collect();
    for &s in &spots {
        let t = after.tile(s);
        ensure!(
            t != Tile::Wall && t != Tile::Stairs,
            "I-03: 床のアイテムが {s}({t:?})"
        );
    }
    let n = spots.len();
    spots.sort();
    spots.dedup();
    ensure!(spots.len() == n, "I-03: 1マスにアイテムが2つ以上");

    // I-04
    ensure!(
        p.inventory.len() <= MAX_INVENTORY,
        "I-04: 持ち物が20を超えた"
    );
    let weapons = p
        .inventory
        .iter()
        .filter(|i| i.equipped && i.category() == Category::Weapon)
        .count();
    let shields = p
        .inventory
        .iter()
        .filter(|i| i.equipped && i.category() == Category::Shield)
        .count();
    let others = p
        .inventory
        .iter()
        .filter(|i| i.equipped && !matches!(i.category(), Category::Weapon | Category::Shield))
        .count();
    ensure!(
        weapons <= 1 && shields <= 1 && others == 0,
        "I-04: 装備が武器{weapons}・盾{shields}・その他{others}"
    );
    for (_, i) in &after.items {
        ensure!(!i.equipped, "I-04: 床のアイテムが装備中");
    }

    // I-05
    ensure!(p.satiety <= 100, "I-05: 腹ぐあい {}", p.satiety);
    ensure!(
        (1..=99).contains(&p.strength),
        "I-05: ちから {}",
        p.strength
    );
    ensure!((1..=20).contains(&p.level), "I-05: レベル {}", p.level);
    ensure!(p.regen < 150, "K-15: regen {}", p.regen);

    // I-06
    if before.started {
        for (k, (&b, &a)) in before
            .identified
            .iter()
            .zip(after.identified.iter())
            .enumerate()
        {
            ensure!(!b || a, "I-06: 識別が取り消された(添字 {k})");
        }
    }

    // I-07
    ensure!(
        (1..=LAST_FLOOR).contains(&after.floor),
        "I-07: 階 {}",
        after.floor
    );
    ensure!(after.turn >= before.turn, "I-07: ターンが減った");

    // I-08
    let arrived = events.iter().any(|e| matches!(e, Event::Arrived { .. }));
    if before.started && !arrived {
        let count = |d: &Dungeon| {
            d.items.len()
                + d.player.inventory.len()
                + d.monsters.iter().filter(|m| m.carried.is_some()).count()
        };
        let mut expect = count(before) as i64;
        for e in events {
            match e {
                Event::Used { .. }
                | Event::Ate { .. }
                | Event::PotionHit { .. }
                | Event::Lost { .. } => expect -= 1,
                Event::Arranged {
                    what: Arrangement::Give { .. },
                } => expect += 1,
                _ => {}
            }
        }
        ensure!(
            count(after) as i64 == expect,
            "I-08: アイテムの数 {} が、イベントから見込んだ {expect} と違う",
            count(after)
        );
    }

    // I-10
    let v = view(after, Some(Role::Player));
    for iv in v.inventory.iter().chain(v.items.iter().map(|(_, i)| i)) {
        if let Some(item) = iv.item {
            ensure!(
                after.is_identified(item.kind),
                "I-10: 未識別の {:?} の中身がプレイヤー視点に出た",
                item.kind
            );
        }
    }
    for m in &v.monsters {
        ensure!(
            after.sees(after.player.pos, m.pos),
            "I-10: 視界の外の m{} がプレイヤー視点に出た",
            m.id
        );
    }
    for (q, _) in &v.traps {
        ensure!(
            after.traps.iter().any(|t| t.pos == *q && t.known),
            "I-10: 見つかっていない罠 {q} がプレイヤー視点に出た"
        );
    }

    // I-15
    if before.started && !arrived && before.floor == after.floor {
        for p in Map::<()>::cells::<Pos>() {
            ensure!(
                !before.memory[p] || after.memory[p],
                "I-15: 記憶が減った {p}"
            );
        }
    }
    if after.map_revealed {
        ensure!(
            after.memory.iter().all(|&m| m),
            "I-15: 地図の巻物の後に記憶にないマス"
        );
    }

    // 巣の眠りは、巣が眠っている間だけ
    let den_asleep = matches!(after.den, Some((_, true)));
    for m in &after.monsters {
        ensure!(
            m.sleep != Sleep::Den || den_asleep,
            "巣が起きた後に m{} が Den の眠り",
            m.id
        );
    }
    Ok(())
}

/// I-09 生成した階の検査。部屋数を返す。
pub fn check_level(level: &Level) -> Result<usize, String> {
    let tile = |p: Pos| {
        if p.inside() {
            level.map[p]
        } else {
            Tile::Wall
        }
    };
    let walkable = |p: Pos| tile(p) != Tile::Wall;
    for r in &level.rooms {
        ensure!(
            r.x >= 1 && r.y >= 1 && r.x + r.w < W && r.y + r.h < H,
            "部屋 {r:?} がマップの内側にない"
        );
    }
    ensure!(
        tile(level.stairs) == Tile::Stairs && level.rooms.iter().any(|r| r.contains(level.stairs)),
        "階段 {} が部屋の内側にない",
        level.stairs
    );
    ensure!(
        tile(level.start) == Tile::Floor,
        "出発位置 {} が Floor でない",
        level.start
    );
    // 階段から8方向・角抜け禁止で全部の通れるマスに届く
    let mut seen = Map::filled(false);
    seen[level.stairs] = true;
    let mut queue = VecDeque::from([level.stairs]);
    while let Some(p) = queue.pop_front() {
        for d in Dir::ALL {
            let q = p.step(d);
            let corner = if d.diagonal() {
                let (dx, dy) = d.delta();
                walkable(Pos::new(p.x + dx, p.y)) && walkable(Pos::new(p.x, p.y + dy))
            } else {
                true
            };
            if q.inside() && walkable(q) && corner && !seen[q] {
                seen[q] = true;
                queue.push_back(q);
            }
        }
    }
    for p in Map::<()>::cells::<Pos>() {
        ensure!(!walkable(p) || seen[p], "{p} に階段から届かない");
    }
    for (p, _) in &level.items {
        ensure!(walkable(*p) && *p != level.stairs, "アイテムが {p}");
    }
    for m in &level.monsters {
        ensure!(
            walkable(m.pos) && m.pos != level.stairs && m.pos != level.start,
            "敵が {}",
            m.pos
        );
    }
    Ok(level.rooms.len())
}
