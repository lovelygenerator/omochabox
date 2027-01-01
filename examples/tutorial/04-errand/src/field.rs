//! 森(SPEC 1.3 の「関数に切り出す」)。地図の読み方と移動の判定だけを、全体の状態に依らない
//! 純粋関数にしている。状態(いる位置・歩数)は全体の `Errand` が持ち、ルールは `errand.rs` から呼ぶ。

/// 森の横幅。
pub const W: u8 = 7;
/// 森の縦幅。
pub const H: u8 = 5;

/// 森の地図(上が奥。1行目が y = 4)。
pub const MAP: [&str; 5] = [
    "#...B.#", // y=4
    "#.##..#", // y=3
    "#....##", // y=2
    "##.#..#", // y=1
    "##T..##", // y=0
];

/// 森に出た直後の位置(入口の1つ上)。
pub const ENTRY: Pos = Pos { x: 2, y: 1 };
/// 狼が出る行(この行より奥)。
pub const WOLF_FROM_Y: u8 = 3;

/// 森の中の位置(x は左から、y は下から)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    /// 横
    pub x: u8,
    /// 縦
    pub y: u8,
}

/// マスの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    /// 壁
    Wall,
    /// 草むら(敵と出会う)
    Grass,
    /// 村の入口
    Town,
    /// ヌシのいるマス
    Boss,
}

/// 歩く向き。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Dir {
    /// 奥(y + 1)
    #[arg(alias = "u")]
    Up,
    /// 手前(y − 1)
    #[arg(alias = "d")]
    Down,
    /// 左
    #[arg(alias = "l")]
    Left,
    /// 右
    #[arg(alias = "r")]
    Right,
}

/// マスの種類(森の外は壁)。
pub fn tile(p: Pos) -> Tile {
    if p.x >= W || p.y >= H {
        return Tile::Wall;
    }
    let row = MAP[usize::from(H - 1 - p.y)].as_bytes();
    match row[usize::from(p.x)] {
        b'#' => Tile::Wall,
        b'T' => Tile::Town,
        b'B' => Tile::Boss,
        _ => Tile::Grass,
    }
}

/// 1歩先の位置(森の外なら `None`)。
pub fn next(p: Pos, dir: Dir) -> Option<Pos> {
    let to = match dir {
        Dir::Up => Pos { x: p.x, y: p.y + 1 },
        Dir::Down => Pos {
            x: p.x,
            y: p.y.checked_sub(1)?,
        },
        Dir::Left => Pos {
            x: p.x.checked_sub(1)?,
            y: p.y,
        },
        Dir::Right => Pos { x: p.x + 1, y: p.y },
    };
    (to.x < W && to.y < H).then_some(to)
}

/// 歩いた先(壁か森の外なら `None`)。R-020 の条件。
pub fn step(p: Pos, dir: Dir) -> Option<(Pos, Tile)> {
    let to = next(p, dir)?;
    match tile(to) {
        Tile::Wall => None,
        t => Some((to, t)),
    }
}

/// 森の中で立てるマスか(I-02)。
pub fn standable(p: Pos) -> bool {
    matches!(tile(p), Tile::Grass | Tile::Boss)
}

/// ヌシのマス。
pub fn boss_pos() -> Pos {
    find(b'B')
}

/// 村の入口のマス。
pub fn town_pos() -> Pos {
    find(b'T')
}

fn find(c: u8) -> Pos {
    for (row, line) in MAP.iter().enumerate() {
        if let Some(x) = line.bytes().position(|b| b == c) {
            return Pos {
                x: x as u8,
                y: H - 1 - row as u8,
            };
        }
    }
    unreachable!("地図に {} がない", c as char)
}
