//! 盤・升・返す石(SPEC 2 章・K-01)。

use std::fmt;
use std::str::FromStr;

use omochabox_kit::{Coord, Grid};

/// 陣営。黒が先手。
#[derive(Clone, Copy, PartialEq, Eq, Hash, omochabox::Arg)]
pub enum Side {
    /// 黒(先手)
    Black,
    /// 白(後手)
    White,
}

impl Side {
    /// 相手。
    pub fn other(self) -> Side {
        match self {
            Side::Black => Side::White,
            Side::White => Side::Black,
        }
    }

    /// 並び(`Layout`)で使う文字。
    pub fn letter(self) -> char {
        match self {
            Side::Black => 'B',
            Side::White => 'W',
        }
    }
}

/// 升。列 a〜h(左から)と行 1〜8(上から)。表記は `d3`。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Square {
    col: u8,
    row: u8,
}

impl Coord for Square {
    fn xy(self) -> (i32, i32) {
        (i32::from(self.col), i32::from(self.row))
    }

    /// `Grid` が盤の中だけを渡す。
    fn from_xy(x: i32, y: i32) -> Self {
        Square {
            col: x as u8,
            row: y as u8,
        }
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", char::from(b'a' + self.col), self.row + 1)
    }
}

/// 失敗の報告と jsonl で読みやすいよう、表記は `Display` と同じ。
impl fmt::Debug for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Square {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match *s.as_bytes() {
            [c @ b'a'..=b'h', r @ b'1'..=b'8'] => Ok(Square {
                col: c - b'a',
                row: r - b'1',
            }),
            _ => Err(format!("升は a1〜h8 です: {s}")),
        }
    }
}

/// 8方向(左上から読む順)。
const DIRS: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

type Cells = Grid<Option<Side>, 8, 8>;

/// 盤。
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Board(Cells);

impl Default for Board {
    /// 始めの盤(SPEC 10 章)。
    fn default() -> Self {
        let mut cells = Cells::filled(None);
        cells.set((3, 3), Some(Side::White));
        cells.set((4, 4), Some(Side::White));
        cells.set((4, 3), Some(Side::Black));
        cells.set((3, 4), Some(Side::Black));
        Board(cells)
    }
}

impl Board {
    /// 全部の升(読む順)。
    pub fn squares() -> impl Iterator<Item = Square> {
        Cells::cells()
    }

    /// その升の石。
    pub fn at(&self, at: Square) -> Option<Side> {
        self.0[at]
    }

    /// 石の数。
    pub fn count(&self, side: Side) -> u8 {
        self.0.iter().filter(|c| **c == Some(side)).count() as u8
    }

    /// K-01: `at` に置いたときに返す石。石のある升は空。
    pub fn flips(&self, side: Side, at: Square) -> Vec<Square> {
        let mut out = Vec::new();
        if self.at(at).is_some() {
            return out;
        }
        let (x, y) = at.xy();
        for (dx, dy) in DIRS {
            let start = out.len();
            let mut n = 1;
            // 自分の石に着いたら、間を返す。空きか盤の外に着いたら、この方向は返さない
            let closed = loop {
                match Cells::at::<Square>(x + dx * n, y + dy * n).map(|q| (q, self.at(q))) {
                    Some((q, Some(s))) if s != side => out.push(q),
                    Some((_, Some(_))) => break true,
                    _ => break false,
                }
                n += 1;
            };
            if !closed {
                out.truncate(start);
            }
        }
        out
    }

    /// 合法手(読む順)。
    pub fn moves(&self, side: Side) -> Vec<Square> {
        Self::squares()
            .filter(|&at| !self.flips(side, at).is_empty())
            .collect()
    }

    /// 合法手が1つでもあるか。
    pub fn can_move(&self, side: Side) -> bool {
        Self::squares().any(|at| !self.flips(side, at).is_empty())
    }

    /// 置いて、`flips` を返した盤。
    pub fn placed(&self, side: Side, at: Square, flips: &[Square]) -> Board {
        let mut cells = self.0;
        cells.set(at, Some(side));
        for &q in flips {
            cells.set(q, Some(side));
        }
        Board(cells)
    }

    /// 上の行から `B` `W` `.` で書いた8行。
    pub fn rows(&self) -> Vec<String> {
        self.0
            .rows()
            .iter()
            .map(|row| row.iter().map(|c| c.map_or('.', Side::letter)).collect())
            .collect()
    }
}

/// 1行の格子(行を `/` で区切る)。jsonl と失敗の報告を読める長さにする。
impl fmt::Debug for Board {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.rows().join("/"))
    }
}

/// 仕込みで渡す盤の並び。上の行から `B` `W` `.` を8文字ずつ、`/` で区切る。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layout(pub Board);

impl fmt::Display for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

impl FromStr for Layout {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let rows: Vec<&str> = s.split('/').collect();
        if rows.len() != 8 || rows.iter().any(|r| r.chars().count() != 8) {
            return Err(format!("並びは8文字の行を8つ、/ で区切ります: {s}"));
        }
        let mut cells = Cells::filled(None);
        for (y, row) in (0..).zip(rows) {
            for (x, c) in (0..).zip(row.chars()) {
                let cell = match c {
                    '.' => None,
                    'B' => Some(Side::Black),
                    'W' => Some(Side::White),
                    _ => return Err(format!("並びに使えるのは B・W・. です: {c}")),
                };
                cells.set((x, y), cell);
            }
        }
        Ok(Layout(Board(cells)))
    }
}
