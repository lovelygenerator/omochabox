//! 階の生成(SPEC 5.2 R-010〜R-019)。生成用の乱数 `g`(K-02)だけを使い、`(seed, 階)` だけで決まる(I-11)。

use super::data::{int, roll_item, roll_monster, Dir, Item, Map, Pos, Rng, Tile};
use super::{Monster, Room, Sleep, Trap};

/// 生成した階。
#[derive(Clone, Debug)]
pub struct Level {
    /// 地形
    pub map: Map<Tile>,
    /// 部屋(生成順)
    pub rooms: Vec<Room>,
    /// 階段
    pub stairs: Pos,
    /// 出発位置
    pub start: Pos,
    /// 床のアイテム
    pub items: Vec<(Pos, Item)>,
    /// 罠
    pub traps: Vec<Trap>,
    /// 敵(id 昇順)
    pub monsters: Vec<Monster>,
    /// 巣(部屋の番号, まだ眠っているか)
    pub den: Option<(usize, bool)>,
    /// 次に振る敵の id
    pub next_id: u32,
}

/// 区画の中身。
#[derive(Clone, Copy)]
enum Cell {
    Room(usize),
    Point(Pos),
}

/// 接続口の向き。
#[derive(Clone, Copy)]
enum Side {
    Right,
    Left,
    Down,
    Up,
}

/// K-02 生成用の乱数。
pub fn gen_rng(seed: u64, floor: u8) -> Rng {
    Rng::new(seed ^ (floor as u64).wrapping_mul(0xA24B_AED4_963E_E407))
}

struct Builder {
    g: Rng,
    floor: u8,
    map: Map<Tile>,
    rooms: Vec<Room>,
}

impl Builder {
    fn set(&mut self, p: Pos, t: Tile) {
        self.map[p] = t;
    }

    fn get(&self, p: Pos) -> Tile {
        self.map[p]
    }

    /// R-014 接続口。出発点を返す。
    fn port(&mut self, cell: Cell, side: Side) -> Pos {
        match cell {
            Cell::Point(p) => p,
            Cell::Room(r) => {
                let room = self.rooms[r].clone();
                let (door, out) = match side {
                    Side::Right | Side::Left => {
                        let y = room.y + int(&mut self.g, room.h);
                        let x = match side {
                            Side::Right => room.x + room.w,
                            _ => room.x - 1,
                        };
                        let out = match side {
                            Side::Right => Pos::new(x + 1, y),
                            _ => Pos::new(x - 1, y),
                        };
                        (Pos::new(x, y), out)
                    }
                    Side::Down | Side::Up => {
                        let x = room.x + int(&mut self.g, room.w);
                        let y = match side {
                            Side::Down => room.y + room.h,
                            _ => room.y - 1,
                        };
                        let out = match side {
                            Side::Down => Pos::new(x, y + 1),
                            _ => Pos::new(x, y - 1),
                        };
                        (Pos::new(x, y), out)
                    }
                };
                self.set(door, Tile::Floor);
                if !self.rooms[r].doors.contains(&door) {
                    self.rooms[r].doors.push(door);
                }
                out
            }
        }
    }

    /// 縦横に進むマスのうち Wall を Corridor にする。
    fn dig(&mut self, from: Pos, to: Pos) {
        let mut p = from;
        loop {
            if self.get(p) == Tile::Wall {
                self.set(p, Tile::Corridor);
            }
            if p == to {
                break;
            }
            p = Pos::new(p.x + (to.x - p.x).signum(), p.y + (to.y - p.y).signum());
        }
    }

    /// R-015 通路。a は左か上の区画。
    fn connect(&mut self, cells: &[Cell; 9], a: usize, b: usize) {
        if b == a + 1 {
            let p = self.port(cells[a], Side::Right);
            let q = self.port(cells[b], Side::Left);
            let mx = p.x + int(&mut self.g, q.x - p.x + 1);
            self.dig(p, Pos::new(mx, p.y));
            self.dig(Pos::new(mx, p.y), Pos::new(mx, q.y));
            self.dig(Pos::new(mx, q.y), q);
        } else {
            let p = self.port(cells[a], Side::Down);
            let q = self.port(cells[b], Side::Up);
            let my = p.y + int(&mut self.g, q.y - p.y + 1);
            self.dig(p, Pos::new(p.x, my));
            self.dig(Pos::new(p.x, my), Pos::new(q.x, my));
            self.dig(Pos::new(q.x, my), q);
        }
    }

    /// 部屋 `r` の内側のマスを選ぶ。
    fn cell_in(&mut self, r: usize) -> Pos {
        let room = &self.rooms[r];
        let (x, y, w, h) = (room.x, room.y, room.w, room.h);
        Pos::new(x + int(&mut self.g, w), y + int(&mut self.g, h))
    }

    /// 部屋のマスを選ぶ(5.2)。`except` の部屋は除く(部屋が1つならその部屋)。
    fn room_cell(&mut self, except: Option<usize>) -> (usize, Pos) {
        let n = self.rooms.len();
        let r = match except {
            Some(x) if n >= 2 => {
                let r = self.g.index(n - 1);
                if r >= x {
                    r + 1
                } else {
                    r
                }
            }
            _ => self.g.index(n),
        };
        (r, self.cell_in(r))
    }
}

/// 隣り合う区画の組 (a, b)(a < b)。
fn adjacent(a: usize, b: usize) -> bool {
    let (a, b) = (a.min(b), a.max(b));
    (b == a + 1 && a % 3 != 2) || b == a + 3
}

/// 階 `floor` を作る(R-010〜R-019)。敵の id は `next_id` から振る。
pub fn generate(seed: u64, floor: u8, next_id: u32) -> Level {
    let mut b = Builder {
        g: gen_rng(seed, floor),
        floor,
        map: Map::filled(Tile::Wall),
        rooms: Vec::new(),
    };

    // R-011 消える区画
    let k = b.g.index(3);
    let mut vanished: Vec<usize> = Vec::new();
    while vanished.len() < k {
        let c = b.g.index(9);
        if !vanished.contains(&c) {
            vanished.push(c);
        }
    }

    // R-012 部屋と点
    let mut cells = [Cell::Point(Pos::default()); 9];
    for (c, cell) in cells.iter_mut().enumerate() {
        let x0 = 20 * (c as i32 % 3);
        let y0 = 8 * (c as i32 / 3);
        if vanished.contains(&c) {
            let p = Pos::new(x0 + 1 + int(&mut b.g, 18), y0 + 1 + int(&mut b.g, 6));
            b.set(p, Tile::Corridor);
            *cell = Cell::Point(p);
        } else {
            let w = 4 + int(&mut b.g, 13);
            let h = 2 + int(&mut b.g, 3);
            let rx = x0 + 1 + int(&mut b.g, 17 - w);
            let ry = y0 + 1 + int(&mut b.g, 5 - h);
            for y in ry + 1..=ry + h {
                for x in rx + 1..=rx + w {
                    b.set(Pos::new(x, y), Tile::Floor);
                }
            }
            b.rooms.push(Room {
                x: rx + 1,
                y: ry + 1,
                w,
                h,
                doors: Vec::new(),
            });
            *cell = Cell::Room(b.rooms.len() - 1);
        }
    }

    // R-013 つなぐ組
    let mut joined: Vec<(usize, usize)> = Vec::new();
    let mut set = vec![b.g.index(9)];
    while set.len() < 9 {
        let mut cand: Vec<(usize, usize)> = Vec::new();
        for &a in &set {
            for bb in 0..9 {
                if !set.contains(&bb) && adjacent(a, bb) {
                    cand.push((a, bb));
                }
            }
        }
        cand.sort();
        let (a, bb) = cand[b.g.index(cand.len())];
        let (lo, hi) = (a.min(bb), a.max(bb));
        b.connect(&cells, lo, hi);
        joined.push((lo, hi));
        set.push(bb);
    }
    let extra = 1 + b.g.index(2);
    for _ in 0..extra {
        let mut cand: Vec<(usize, usize)> = Vec::new();
        for a in 0..9 {
            for bb in a + 1..9 {
                if adjacent(a, bb) && !joined.contains(&(a, bb)) {
                    cand.push((a, bb));
                }
            }
        }
        if cand.is_empty() {
            break;
        }
        let (a, bb) = cand[b.g.index(cand.len())];
        b.connect(&cells, a, bb);
        joined.push((a, bb));
    }

    // R-016 階段と出発位置
    let (stairs_room, stairs) = b.room_cell(None);
    b.set(stairs, Tile::Stairs);
    let start_room = if b.rooms.len() >= 2 {
        let n = b.rooms.len();
        let r = b.g.index(n - 1);
        if r >= stairs_room {
            r + 1
        } else {
            r
        }
    } else {
        stairs_room
    };
    let mut start = stairs;
    for _ in 0..10 {
        start = b.cell_in(start_room);
        if start != stairs {
            break;
        }
    }
    if start == stairs {
        start = Dir::ALL
            .iter()
            .map(|&d| stairs.step(d))
            .find(|&p| p.inside() && b.get(p) == Tile::Floor)
            .unwrap_or(stairs);
    }

    // R-017 アイテム
    let mut items: Vec<(Pos, Item)> = Vec::new();
    let count = 3 + b.g.index(3) + floor as usize / 3;
    for _ in 0..count {
        place_item(&mut b, &mut items, None, stairs, start);
    }

    // R-018 罠
    let mut traps: Vec<Trap> = Vec::new();
    let count = floor as usize / 2 + b.g.index(2);
    for _ in 0..count {
        for _ in 0..10 {
            let (_, p) = b.room_cell(None);
            let taken = items.iter().any(|(q, _)| *q == p)
                || p == stairs
                || p == start
                || traps.iter().any(|t| t.pos == p);
            if !taken {
                let kind = super::data::TrapKind::ALL[b.g.index(3)];
                traps.push(Trap {
                    pos: p,
                    kind,
                    known: false,
                });
                break;
            }
        }
    }

    // R-019 敵と巣
    let mut monsters: Vec<Monster> = Vec::new();
    let mut next = next_id;
    let start_room_of = |rooms: &[Room], p: Pos| rooms.iter().position(|r| r.contains(p));
    let start_room_idx = start_room_of(&b.rooms, start).unwrap_or(start_room);
    let mut den = None;
    if b.rooms.len() >= 2 && floor >= 3 && b.g.percent(20) {
        let n = b.rooms.len();
        let r = {
            let r = b.g.index(n - 1);
            if r >= start_room_idx {
                r + 1
            } else {
                r
            }
        };
        let count = 5 + floor as usize / 2;
        'outer: for _ in 0..count {
            let mut placed = false;
            for _ in 0..10 {
                let p = b.cell_in(r);
                if p != stairs && monsters.iter().all(|m| m.pos != p) {
                    let kind = roll_monster(&mut b.g, b.floor);
                    let mut m = Monster::new(next, kind, p);
                    m.sleep = Sleep::Den;
                    monsters.push(m);
                    next += 1;
                    placed = true;
                    break;
                }
            }
            if !placed {
                break 'outer;
            }
        }
        for _ in 0..4 {
            place_item(&mut b, &mut items, Some(r), stairs, start);
        }
        den = Some((r, true));
    }
    let count = 3 + floor as usize / 2;
    for _ in 0..count {
        for _ in 0..10 {
            let (_, p) = b.room_cell(Some(start_room_idx));
            if p != stairs && p != start && monsters.iter().all(|m| m.pos != p) {
                let kind = roll_monster(&mut b.g, b.floor);
                monsters.push(Monster::new(next, kind, p));
                next += 1;
                break;
            }
        }
    }

    Level {
        map: b.map,
        rooms: b.rooms,
        stairs,
        start,
        items,
        traps,
        monsters,
        den,
        next_id: next,
    }
}

/// R-017 の置き方。`room` を指定するとその部屋の中だけ(巣)。
fn place_item(
    b: &mut Builder,
    items: &mut Vec<(Pos, Item)>,
    room: Option<usize>,
    stairs: Pos,
    start: Pos,
) {
    for _ in 0..10 {
        let p = match room {
            Some(r) => b.cell_in(r),
            None => b.room_cell(None).1,
        };
        if p != stairs && p != start && items.iter().all(|(q, _)| *q != p) {
            let item = roll_item(&mut b.g);
            items.push((p, item));
            return;
        }
    }
}
