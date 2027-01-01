//! 定義データ(SPEC 10 章)。ルールとは分けて持つ。

/// 盤の横のマス数(x = 0〜12)。
pub const W: u8 = 13;
/// 盤の縦のマス数(y = 0〜10。0 が手前の岸、10 が向こう岸)。
pub const H: u8 = 11;
/// 向こう岸の行。
pub const GOAL_Y: u8 = H - 1;
/// 巣の x(10 行目)。
pub const NESTS: [u8; 4] = [1, 4, 8, 11];
/// かえるが現れる位置。
pub const START: (u8, u8) = (6, 0);
/// 残機の初期値。
pub const LIVES: u8 = 3;
/// 1回の命の時間(ティック)。
pub const TIME: u16 = 200;
/// とんぼが現れる間隔(ティック)と、いる長さ。
pub const FLY_EVERY: u32 = 60;
/// とんぼがいる長さ(ティック)。
pub const FLY_STAY: u16 = 40;

/// 列の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneKind {
    /// 道路(`#` が車。車のマスに入ると死ぬ)
    Road,
    /// 川(`#` が丸太。丸太のないマスに入ると死ぬ)
    River,
}

/// 動く列の定義。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lane {
    /// 行
    pub y: u8,
    /// 種類
    pub kind: LaneKind,
    /// 向き(+1 で右、-1 で左)
    pub dir: i8,
    /// 何ティックごとに1マス動くか
    pub period: u32,
    /// 模様(13 文字。`#` が車・丸太)
    pub pattern: &'static str,
}

/// 動く列(下から上の順。乱数もこの順に引く)。
pub const LANES: [Lane; 8] = [
    lane(1, LaneKind::Road, 1, 3, "..##.....##.."),
    lane(2, LaneKind::Road, -1, 2, "#....#....#.."),
    lane(3, LaneKind::Road, 1, 4, ".###......###"),
    lane(4, LaneKind::Road, -1, 1, "......#......"),
    lane(6, LaneKind::River, 1, 3, "###...####..."),
    lane(7, LaneKind::River, -1, 2, "..####...###."),
    lane(8, LaneKind::River, 1, 4, "####....###.."),
    lane(9, LaneKind::River, -1, 3, ".###..###...."),
];

const fn lane(y: u8, kind: LaneKind, dir: i8, period: u32, pattern: &'static str) -> Lane {
    Lane {
        y,
        kind,
        dir,
        period,
        pattern,
    }
}

/// 行 `y` の列の番号(`LANES` の添字)。動く列でなければ `None`。
pub fn lane_at(y: u8) -> Option<usize> {
    LANES.iter().position(|l| l.y == y)
}

/// 巣の番号(0〜3)。巣のマスでなければ `None`。
pub fn nest_at(x: u8) -> Option<usize> {
    NESTS.iter().position(|&n| n == x)
}
