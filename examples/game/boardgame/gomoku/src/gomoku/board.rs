//! 盤・交点・並び・禁じ手(SPEC 2 章・K-01〜K-04)。

use std::fmt;
use std::str::FromStr;

use omochabox_kit::{Coord, Grid};

/// 盤の一辺。
pub const SIZE: usize = 15;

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

/// 黒の禁じ手の設定。
#[derive(Clone, Copy, PartialEq, Eq, Hash, omochabox::Arg)]
pub enum Rule {
    /// 禁じ手なし。5つ以上並べば勝ち(既定)
    Free,
    /// 黒だけに禁じ手(三三・四四・長連)がある。黒はちょうど5つで勝ち
    Renju,
}

/// 黒の禁じ手の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foul {
    /// 長連: 6つ以上並ぶ
    Overline,
    /// 四四: 四が2つ以上できる
    DoubleFour,
    /// 三三: 三が2つ以上できる
    DoubleThree,
}

/// 交点。列 a〜o(左から)と行 1〜15(下から)。表記は `h8`。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point {
    /// 上から(格子の行)
    y: u8,
    x: u8,
}

impl Coord for Point {
    fn xy(self) -> (i32, i32) {
        (i32::from(self.x), i32::from(self.y))
    }

    /// `Grid` が盤の中だけを渡す。
    fn from_xy(x: i32, y: i32) -> Self {
        Point {
            x: x as u8,
            y: y as u8,
        }
    }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", char::from(b'a' + self.x), SIZE as u8 - self.y)
    }
}

/// 失敗の報告と jsonl で読みやすいよう、表記は `Display` と同じ。
impl fmt::Debug for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Point {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let row = |t: &[u8]| match *t {
            [r @ b'1'..=b'9'] => Some(r - b'0'),
            [b'1', r @ b'0'..=b'5'] => Some(10 + r - b'0'),
            _ => None,
        };
        match *s.as_bytes() {
            [c @ b'a'..=b'o', ref rest @ ..] => row(rest).map(|r| Point {
                x: c - b'a',
                y: SIZE as u8 - r,
            }),
            _ => None,
        }
        .ok_or_else(|| format!("交点は a1〜o15 です: {s}"))
    }
}

/// 並びを見る4つの向き(横・縦・斜め2つ)。逆向きは符号を変えて見る。
pub(crate) const AXES: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];

type Cells = Grid<Option<Side>, SIZE, SIZE>;

/// 盤。始めは空。
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Board(Cells);

impl Default for Board {
    fn default() -> Self {
        Board(Cells::filled(None))
    }
}

impl Board {
    /// 全部の交点(読む順)。
    pub fn points() -> impl Iterator<Item = Point> {
        Cells::cells()
    }

    /// その交点の石。
    pub fn at(&self, at: Point) -> Option<Side> {
        self.0[at]
    }

    /// 座標の交点と石。盤の外は `None`。
    pub(crate) fn look(&self, x: i32, y: i32) -> Option<(Point, Option<Side>)> {
        Cells::at::<Point>(x, y).map(|q| (q, self.at(q)))
    }

    /// 石の数。
    pub fn count(&self, side: Side) -> u8 {
        self.0.iter().filter(|c| **c == Some(side)).count() as u8
    }

    /// 石を置いた盤。
    pub fn placed(&self, side: Side, at: Point) -> Board {
        let mut cells = self.0;
        cells.set(at, Some(side));
        Board(cells)
    }

    /// `at` の隣から `dir` の向きに続く `side` の石と、その先の最初の交点(石があるか盤の外なら `None`)。
    fn run(&self, side: Side, at: Point, dir: (i32, i32)) -> (Vec<Point>, Option<Point>) {
        let (x, y) = at.xy();
        let mut stones = Vec::new();
        for n in 1.. {
            match self.look(x + dir.0 * n, y + dir.1 * n) {
                Some((q, Some(s))) if s == side => stones.push(q),
                Some((q, None)) => return (stones, Some(q)),
                _ => break,
            }
        }
        (stones, None)
    }

    /// K-01: `at` に `side` の石があるとして、`axis` の向きに切れ目なく並ぶ数と、両端の空き。
    fn row(&self, side: Side, at: Point, axis: (i32, i32)) -> (usize, [Option<Point>; 2]) {
        let (a, before) = self.run(side, at, (-axis.0, -axis.1));
        let (b, after) = self.run(side, at, axis);
        (a.len() + 1 + b.len(), [before, after])
    }

    /// K-02: `at` に置くと勝ちになる並び(交点の順)。勝ちにならなければ空。
    pub fn winning(&self, rule: Rule, side: Side, at: Point) -> Vec<Point> {
        let mut out = Vec::new();
        for axis in AXES {
            if self.wins_on(rule, side, at, axis) {
                out.push(at);
                out.extend(self.run(side, at, (-axis.0, -axis.1)).0);
                out.extend(self.run(side, at, axis).0);
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// K-02 と同じ判定を、並びを作らずに答える。
    pub fn wins(&self, rule: Rule, side: Side, at: Point) -> bool {
        AXES.iter().any(|&axis| self.wins_on(rule, side, at, axis))
    }

    /// 禁じ手ありの黒はちょうど5つ、そのほかは5つ以上で勝ち。
    fn wins_on(&self, rule: Rule, side: Side, at: Point, axis: (i32, i32)) -> bool {
        let n = self.row(side, at, axis).0;
        n == 5 || (n > 5 && !(rule == Rule::Renju && side == Side::Black))
    }

    /// K-03: 空きの `at` に黒が置くと禁じ手になるか。五ができるなら禁じ手ではない。
    pub fn foul(&self, at: Point) -> Option<Foul> {
        let rows = AXES.map(|axis| self.row(Side::Black, at, axis).0);
        if rows.contains(&5) {
            return None;
        }
        if rows.iter().any(|&n| n > 5) {
            return Some(Foul::Overline);
        }
        let next = self.placed(Side::Black, at);
        let fours = AXES.map(|axis| next.fours(at, axis));
        if fours.iter().sum::<usize>() >= 2 {
            return Some(Foul::DoubleFour);
        }
        let threes = AXES
            .iter()
            .zip(fours)
            .filter(|&(&axis, n)| n == 0 && next.is_three(at, axis))
            .count();
        (threes >= 2).then_some(Foul::DoubleThree)
    }

    /// `at` の黒石を通る `axis` の並びで、あと1つでちょうど五になる交点。
    fn fives(&self, at: Point, axis: (i32, i32)) -> [bool; 2] {
        let (_, ends) = self.row(Side::Black, at, axis);
        ends.map(|end| end.is_some_and(|e| self.row(Side::Black, e, axis).0 == 5))
    }

    /// `at` の黒石を含む、`axis` の向きの四の数(0〜2)。両端とも五になる四連(達四)は1つと数える。
    fn fours(&self, at: Point, axis: (i32, i32)) -> usize {
        if self.is_straight_four(at, axis) {
            return 1;
        }
        self.fives(at, axis).iter().filter(|five| **five).count()
    }

    /// 達四: 切れ目のない4つで、両端のどちらに置いてもちょうど五になる。
    fn is_straight_four(&self, at: Point, axis: (i32, i32)) -> bool {
        self.row(Side::Black, at, axis).0 == 4 && self.fives(at, axis) == [true, true]
    }

    /// K-04: `at` の黒石を含む三か。あと1つで達四になり、その1つが禁じ手でも五でもない。
    fn is_three(&self, at: Point, axis: (i32, i32)) -> bool {
        let (_, ends) = self.row(Side::Black, at, axis);
        ends.into_iter().flatten().any(|e| {
            self.placed(Side::Black, e).is_straight_four(at, axis)
                && !self.wins(Rule::Renju, Side::Black, e)
                && self.foul(e).is_none()
        })
    }

    /// 空きで、禁じ手でもない交点か。
    pub fn is_legal(&self, rule: Rule, side: Side, at: Point) -> bool {
        self.at(at).is_none()
            && (rule == Rule::Free || side == Side::White || self.foul(at).is_none())
    }

    /// 上の行から `B` `W` `.` で書いた15行。
    pub fn rows(&self) -> Vec<String> {
        self.0
            .rows()
            .iter()
            .map(|row| row.iter().map(|c| c.map_or('.', Side::letter)).collect())
            .collect()
    }
}

/// 1行の並び。行を `/` で区切り、続く空きは数で書く(チェスの FEN と同じ考え方)。
impl fmt::Display for Board {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, row) in self.rows().iter().enumerate() {
            if i > 0 {
                f.write_str("/")?;
            }
            let mut empty = 0;
            for c in row.chars() {
                if c == '.' {
                    empty += 1;
                    continue;
                }
                if empty > 0 {
                    write!(f, "{empty}")?;
                    empty = 0;
                }
                write!(f, "{c}")?;
            }
            if empty > 0 {
                write!(f, "{empty}")?;
            }
        }
        Ok(())
    }
}

/// jsonl と失敗の報告を読める長さにする。
impl fmt::Debug for Board {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// 仕込みで渡す盤の並び。上の行から15行を `/` で区切る。石は `B` `W`、空きは `.` か続く数。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layout(pub Board);

impl fmt::Display for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// 並びの1行を、升15個に読む。
fn parse_row(row: &str) -> Option<Vec<Option<Side>>> {
    let mut cells = Vec::new();
    let mut empty = 0;
    for c in row.chars() {
        if let Some(d) = c.to_digit(10) {
            empty = empty * 10 + d as usize;
            if empty > SIZE {
                return None;
            }
            continue;
        }
        cells.resize(cells.len() + std::mem::take(&mut empty), None);
        cells.push(match c {
            '.' => None,
            'B' => Some(Side::Black),
            'W' => Some(Side::White),
            _ => return None,
        });
    }
    cells.resize(cells.len() + empty, None);
    (cells.len() == SIZE).then_some(cells)
}

impl FromStr for Layout {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let rows: Option<Vec<_>> = s.split('/').map(parse_row).collect();
        let Some(rows) = rows.filter(|rows| rows.len() == SIZE) else {
            return Err(format!(
                "並びは15行を / で区切り、各行を B・W・空き(. か数)で15個分書きます: {s}"
            ));
        };
        let mut cells = Cells::filled(None);
        for (y, row) in (0..).zip(rows) {
            for (x, cell) in (0..).zip(row) {
                cells.set((x, y), cell);
            }
        }
        Ok(Layout(Board(cells)))
    }
}
