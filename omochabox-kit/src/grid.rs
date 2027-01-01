//! 幅と高さが決まった盤の格子。
//!
//! 升の位置はゲームの型(`Cell { col, row }` など)のまま使い、[`Coord`] を実装して
//! 格子の座標 `(x, y)`(左上が `(0, 0)`、x は右へ、y は下へ)との行き来だけを書く。
//! 大きさが面や生成で変わる盤は、大きさを値で持つ [`DynGrid`]。
//! 隣の取り方は [`Neighborhood`] を実装した型で選ぶ(`type Adj = omochabox_kit::Four;` の1行で差し替える)。
//! 升の並び(`cells`・`around` など)はどれも**読む順**(行が上から、各行は左から)。
//!
//! ```
//! use omochabox_kit::{Four, Grid};
//!
//! let mut g: Grid<u8, 3, 2> = Grid::filled(0);
//! g.set((1, 0), 7);
//! assert_eq!(*g.get((1, 0)), 7);
//! g[(2, 1)] = 3; // 添字は升の位置
//! assert_eq!(g[(2, 1)], 3);
//! // 4 方向の隣(盤の外は除く。読む順)
//! let n: Vec<(i32, i32)> = Grid::<u8, 3, 2>::neighbors::<Four, _>((0, 0)).collect();
//! assert_eq!(n, [(1, 0), (0, 1)]);
//! assert_eq!(Grid::<u8, 3, 2>::at::<(i32, i32)>(3, 0), None);
//! ```

use std::fmt;

/// 升の位置の型と、格子の座標 `(x, y)` との行き来。
pub trait Coord: Copy {
    /// 格子の座標(左上が `(0, 0)`)。
    fn xy(self) -> (i32, i32);
    /// 格子の座標から(範囲は [`Grid`] が確かめてから呼ぶ)。
    fn from_xy(x: i32, y: i32) -> Self;
}

impl Coord for (i32, i32) {
    fn xy(self) -> (i32, i32) {
        self
    }
    fn from_xy(x: i32, y: i32) -> Self {
        (x, y)
    }
}

/// 隣の取り方(カテゴリ「空間」の境界)。実装は関連定数と関連関数だけで、状態を持たない。
pub trait Neighborhood {
    /// 隣への差分(読む順)。
    const OFFSETS: &'static [(i32, i32)];
    /// この隣り方で数えた2点の距離(隣へ1歩で1)。
    fn distance(a: (i32, i32), b: (i32, i32)) -> u32;
}

/// 上下左右の4方向。距離はマンハッタン距離。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Four;

impl Neighborhood for Four {
    const OFFSETS: &'static [(i32, i32)] = &[(0, -1), (-1, 0), (1, 0), (0, 1)];
    fn distance(a: (i32, i32), b: (i32, i32)) -> u32 {
        a.0.abs_diff(b.0) + a.1.abs_diff(b.1)
    }
}

/// 斜めを含む8方向。距離はチェビシェフ距離。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Eight;

impl Neighborhood for Eight {
    const OFFSETS: &'static [(i32, i32)] = &[
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ];
    fn distance(a: (i32, i32), b: (i32, i32)) -> u32 {
        a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
    }
}

/// 幅 `W`・高さ `H` の格子。升ごとに値 `T` を1つ持つ(`rows[y][x]`)。
///
/// 値として持てる(`Clone`・比較・ハッシュ)。`Debug` は行の配列と同じ表記。
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Grid<T, const W: usize, const H: usize> {
    rows: [[T; W]; H],
}

impl<T: fmt::Debug, const W: usize, const H: usize> fmt::Debug for Grid<T, W, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.rows.fmt(f)
    }
}

/// `grid[c]` は [`Grid::get`] と同じ(盤の外なら panic)。
impl<T, C: Coord, const W: usize, const H: usize> std::ops::Index<C> for Grid<T, W, H> {
    type Output = T;
    fn index(&self, c: C) -> &T {
        self.get(c)
    }
}

/// `grid[c] = v` は [`Grid::set`] と同じ(盤の外なら panic)。
impl<T, C: Coord, const W: usize, const H: usize> std::ops::IndexMut<C> for Grid<T, W, H> {
    fn index_mut(&mut self, c: C) -> &mut T {
        self.get_mut(c)
    }
}

impl<T: Default, const W: usize, const H: usize> Default for Grid<T, W, H> {
    fn default() -> Self {
        Grid {
            rows: core::array::from_fn(|_| core::array::from_fn(|_| T::default())),
        }
    }
}

impl<T, const W: usize, const H: usize> Grid<T, W, H> {
    /// 幅。
    pub const WIDTH: usize = W;
    /// 高さ。
    pub const HEIGHT: usize = H;
    /// 升の数。
    pub const LEN: usize = W * H;

    /// 全部の升を同じ値にする。
    pub fn filled(value: T) -> Self
    where
        T: Copy,
    {
        Grid {
            rows: [[value; W]; H],
        }
    }

    /// 行の配列から(`rows[y][x]`)。
    pub fn from_rows(rows: [[T; W]; H]) -> Self {
        Grid { rows }
    }

    /// 升ごとに関数で値を作る(読む順に呼ぶ)。
    pub fn from_fn<C: Coord>(mut f: impl FnMut(C) -> T) -> Self {
        Grid {
            rows: core::array::from_fn(|y| {
                core::array::from_fn(|x| f(C::from_xy(x as i32, y as i32)))
            }),
        }
    }

    /// 行の配列。
    pub fn rows(&self) -> &[[T; W]; H] {
        &self.rows
    }

    /// 座標が盤の中か。
    pub fn contains(x: i32, y: i32) -> bool {
        (0..W as i32).contains(&x) && (0..H as i32).contains(&y)
    }

    /// 座標の升(盤の外なら None)。
    pub fn at<C: Coord>(x: i32, y: i32) -> Option<C> {
        Self::contains(x, y).then(|| C::from_xy(x, y))
    }

    /// 読む順の番号(0..`LEN`)。
    ///
    /// # Panics
    ///
    /// 升が盤の外のとき。
    pub fn index<C: Coord>(c: C) -> usize {
        let (x, y) = Self::checked(c);
        y * W + x
    }

    /// 読む順の番号から升を作る。
    ///
    /// # Panics
    ///
    /// 番号が `LEN` 以上のとき。
    pub fn from_index<C: Coord>(i: usize) -> C {
        assert!(i < W * H, "番号 {i} が盤の外({W}×{H})");
        C::from_xy((i % W) as i32, (i / W) as i32)
    }

    /// 全部の升(読む順)。
    pub fn cells<C: Coord>() -> impl Iterator<Item = C> {
        (0..W * H).map(Self::from_index)
    }

    /// 隣の升(`N` の隣り方。盤の外は除く。`N::OFFSETS` の順。`Four` と `Eight` は読む順)。
    pub fn neighbors<N: Neighborhood, C: Coord>(c: C) -> impl Iterator<Item = C> {
        let (x, y) = c.xy();
        N::OFFSETS
            .iter()
            .filter_map(move |(dx, dy)| Self::at(x + dx, y + dy))
    }

    /// 周りの升(自分を除く、半径 `r` の正方形。盤の外は除く。読む順)。
    pub fn around<C: Coord>(c: C, r: i32) -> impl Iterator<Item = C> {
        let (x, y) = c.xy();
        (-r..=r)
            .flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy)))
            .filter(|&d| d != (0, 0))
            .filter_map(move |(dx, dy)| Self::at(x + dx, y + dy))
    }

    /// 升の値。
    ///
    /// # Panics
    ///
    /// 升が盤の外のとき。
    pub fn get<C: Coord>(&self, c: C) -> &T {
        let (x, y) = Self::checked(c);
        &self.rows[y][x]
    }

    /// 升の値(書き換え)。
    ///
    /// # Panics
    ///
    /// 升が盤の外のとき。
    pub fn get_mut<C: Coord>(&mut self, c: C) -> &mut T {
        let (x, y) = Self::checked(c);
        &mut self.rows[y][x]
    }

    /// 升の値を置き換える。
    ///
    /// # Panics
    ///
    /// 升が盤の外のとき。
    pub fn set<C: Coord>(&mut self, c: C, value: T) {
        *self.get_mut(c) = value;
    }

    /// 2つの升の値を入れ替える。
    ///
    /// # Panics
    ///
    /// どちらかの升が盤の外のとき。
    pub fn swap<C: Coord>(&mut self, a: C, b: C) {
        let ((ax, ay), (bx, by)) = (Self::checked(a), Self::checked(b));
        if ay == by {
            self.rows[ay].swap(ax, bx);
            return;
        }
        let (top, bottom) = self.rows.split_at_mut(ay.max(by));
        let (first, second) = if ay < by {
            (&mut top[ay][ax], &mut bottom[0][bx])
        } else {
            (&mut top[by][bx], &mut bottom[0][ax])
        };
        std::mem::swap(first, second);
    }

    /// 値(読む順)。
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.rows.iter().flatten()
    }

    /// 値(読む順。書き換え)。
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.rows.iter_mut().flatten()
    }

    /// 条件に当たる升(読む順)。
    pub fn positions<C: Coord>(&self, mut f: impl FnMut(&T) -> bool) -> Vec<C> {
        Self::cells::<C>().filter(|c| f(self.get(*c))).collect()
    }

    fn checked<C: Coord>(c: C) -> (usize, usize) {
        let (x, y) = c.xy();
        assert!(Self::contains(x, y), "升 ({x}, {y}) が盤の外({W}×{H})");
        (x as usize, y as usize)
    }
}

/// 大きさを値で持つ格子(大きさが面や生成で変わる盤)。升ごとに値 `T` を1つ持つ(読む順の1列)。
///
/// 使い方は [`Grid`] と同じで、大きさを `self` から読む(`g.contains(x, y)`・`g.index(c)` など)。
/// `Debug` は大きさと値の列。
///
/// ```
/// use omochabox_kit::{DynGrid, Four};
///
/// let mut g = DynGrid::filled(3, 2, '.');
/// g.set((2, 1), '#');
/// assert_eq!(g.positions::<(i32, i32)>(|c| *c == '#'), [(2, 1)]);
/// assert_eq!(g.neighbors::<Four, (i32, i32)>((2, 1)).count(), 2);
/// ```
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct DynGrid<T> {
    width: u16,
    height: u16,
    cells: Vec<T>,
}

/// 読む順の番号で引く(`g[g.index(c)]`)。
impl<T> std::ops::Index<usize> for DynGrid<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        &self.cells[i]
    }
}

impl<T> std::ops::IndexMut<usize> for DynGrid<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        &mut self.cells[i]
    }
}

impl<T> Default for DynGrid<T> {
    /// 0×0 の格子。
    fn default() -> Self {
        DynGrid {
            width: 0,
            height: 0,
            cells: Vec::new(),
        }
    }
}

impl<T> DynGrid<T> {
    /// 全部の升を同じ値にする。
    pub fn filled(width: u16, height: u16, value: T) -> Self
    where
        T: Clone,
    {
        DynGrid {
            width,
            height,
            cells: vec![value; usize::from(width) * usize::from(height)],
        }
    }

    /// 升ごとに関数で値を作る(読む順に呼ぶ)。
    pub fn from_fn<C: Coord>(width: u16, height: u16, mut f: impl FnMut(C) -> T) -> Self {
        let (w, h) = (usize::from(width), usize::from(height));
        DynGrid {
            width,
            height,
            cells: (0..w * h)
                .map(|i| f(C::from_xy((i % w) as i32, (i / w) as i32)))
                .collect(),
        }
    }

    /// 読む順の1列の値から(数が `width × height` でなければ None)。直列化から読み戻すときなど。
    pub fn from_vec(width: u16, height: u16, cells: Vec<T>) -> Option<Self> {
        (cells.len() == usize::from(width) * usize::from(height)).then_some(DynGrid {
            width,
            height,
            cells,
        })
    }

    /// 幅。
    pub fn width(&self) -> u16 {
        self.width
    }

    /// 高さ。
    pub fn height(&self) -> u16 {
        self.height
    }

    /// 升の数。
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// 升がないか(幅か高さが 0)。
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// 座標が盤の中か。
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (0..i32::from(self.width)).contains(&x) && (0..i32::from(self.height)).contains(&y)
    }

    /// 座標の升(盤の外なら None)。
    pub fn at<C: Coord>(&self, x: i32, y: i32) -> Option<C> {
        self.contains(x, y).then(|| C::from_xy(x, y))
    }

    /// 読む順の番号(0..`len`)。
    ///
    /// # Panics
    ///
    /// 升が盤の外のとき。
    pub fn index<C: Coord>(&self, c: C) -> usize {
        let (x, y) = self.checked(c);
        y * usize::from(self.width) + x
    }

    /// 読む順の番号から升を作る。
    ///
    /// # Panics
    ///
    /// 番号が `len` 以上のとき。
    pub fn from_index<C: Coord>(&self, i: usize) -> C {
        assert!(
            i < self.len(),
            "番号 {i} が盤の外({}×{})",
            self.width,
            self.height
        );
        let w = usize::from(self.width);
        C::from_xy((i % w) as i32, (i / w) as i32)
    }

    /// 全部の升(読む順)。
    pub fn cells<C: Coord>(&self) -> impl Iterator<Item = C> + '_ {
        (0..self.len()).map(|i| self.from_index(i))
    }

    /// 隣の升(`N` の隣り方。盤の外は除く。`N::OFFSETS` の順)。
    pub fn neighbors<N: Neighborhood, C: Coord>(&self, c: C) -> impl Iterator<Item = C> + '_ {
        let (x, y) = c.xy();
        N::OFFSETS
            .iter()
            .filter_map(move |(dx, dy)| self.at(x + dx, y + dy))
    }

    /// 周りの升(自分を除く、半径 `r` の正方形。盤の外は除く。読む順)。
    pub fn around<C: Coord>(&self, c: C, r: i32) -> impl Iterator<Item = C> + '_ {
        let (x, y) = c.xy();
        (-r..=r)
            .flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy)))
            .filter(|&d| d != (0, 0))
            .filter_map(move |(dx, dy)| self.at(x + dx, y + dy))
    }

    /// 升の値。
    ///
    /// # Panics
    ///
    /// 升が盤の外のとき。
    pub fn get<C: Coord>(&self, c: C) -> &T {
        let i = self.index(c);
        &self.cells[i]
    }

    /// 升の値(盤の外なら None)。
    pub fn try_get(&self, x: i32, y: i32) -> Option<&T> {
        self.contains(x, y)
            .then(|| &self.cells[y as usize * usize::from(self.width) + x as usize])
    }

    /// 升の値(書き換え)。
    ///
    /// # Panics
    ///
    /// 升が盤の外のとき。
    pub fn get_mut<C: Coord>(&mut self, c: C) -> &mut T {
        let i = self.index(c);
        &mut self.cells[i]
    }

    /// 升の値を置き換える。
    ///
    /// # Panics
    ///
    /// 升が盤の外のとき。
    pub fn set<C: Coord>(&mut self, c: C, value: T) {
        *self.get_mut(c) = value;
    }

    /// 2つの升の値を入れ替える。
    ///
    /// # Panics
    ///
    /// どちらかの升が盤の外のとき。
    pub fn swap<C: Coord>(&mut self, a: C, b: C) {
        let (i, j) = (self.index(a), self.index(b));
        self.cells.swap(i, j);
    }

    /// 値(読む順の1列)。
    pub fn as_slice(&self) -> &[T] {
        &self.cells
    }

    /// 値(読む順の1列。書き換え)。
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.cells
    }

    /// 値(読む順)。
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.cells.iter()
    }

    /// 条件に当たる升(読む順)。
    pub fn positions<C: Coord>(&self, mut f: impl FnMut(&T) -> bool) -> Vec<C> {
        let w = usize::from(self.width);
        self.cells
            .iter()
            .enumerate()
            .filter(|(_, v)| f(v))
            .map(|(i, _)| C::from_xy((i % w) as i32, (i / w) as i32))
            .collect()
    }

    fn checked<C: Coord>(&self, c: C) -> (usize, usize) {
        let (x, y) = c.xy();
        assert!(
            self.contains(x, y),
            "升 ({x}, {y}) が盤の外({}×{})",
            self.width,
            self.height
        );
        (x as usize, y as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type G = Grid<u8, 4, 3>;

    #[test]
    fn 番号と升は読む順で往復する() {
        for i in 0..G::LEN {
            let c: (i32, i32) = G::from_index(i);
            assert_eq!(G::index(c), i);
        }
        let cells: Vec<(i32, i32)> = G::cells().take(5).collect();
        assert_eq!(cells, [(0, 0), (1, 0), (2, 0), (3, 0), (0, 1)]);
    }

    #[test]
    fn 隣と周りは盤の外を除いて読む順() {
        let n: Vec<(i32, i32)> = G::neighbors::<Eight, _>((0, 0)).collect();
        assert_eq!(n, [(1, 0), (0, 1), (1, 1)]);
        let a: Vec<(i32, i32)> = G::around((3, 2), 1).collect();
        assert_eq!(a, [(2, 1), (3, 1), (2, 2)]);
        assert_eq!(Four::distance((0, 0), (3, 2)), 5);
        assert_eq!(Eight::distance((0, 0), (3, 2)), 3);
    }

    #[test]
    fn 大きさを値で持つ格子も同じ番号と並び() {
        let d = DynGrid::from_fn(4, 3, |(x, y): (i32, i32)| (y * 4 + x) as u8);
        let g = G::from_fn(|(x, y): (i32, i32)| (y * 4 + x) as u8);
        assert!(d.iter().eq(g.iter()));
        for i in 0..G::LEN {
            let c: (i32, i32) = G::from_index(i);
            assert_eq!(d.index(c), i);
            assert_eq!(d.from_index::<(i32, i32)>(i), c);
        }
        let a: Vec<(i32, i32)> = d.around((3, 2), 1).collect();
        assert_eq!(a, G::around((3, 2), 1).collect::<Vec<_>>());
        assert_eq!(d.try_get(4, 0), None);
        assert_eq!(d.try_get(3, 2), Some(&11));
    }

    #[test]
    fn 入れ替えと条件の升() {
        let mut g = G::from_fn(|(x, y): (i32, i32)| (y * 4 + x) as u8);
        g.swap((0, 0), (3, 2));
        assert_eq!(*g.get((0, 0)), 11);
        assert_eq!(*g.get((3, 2)), 0);
        let big: Vec<(i32, i32)> = g.positions(|v| *v >= 10);
        assert_eq!(big, [(0, 0), (2, 2)]);
        assert_eq!(format!("{:?}", Grid::<u8, 2, 1>::filled(1)), "[[1, 1]]");
    }
}
