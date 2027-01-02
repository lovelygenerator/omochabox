//! Grids for boards of a fixed width and height.
//!
//! Keep using your game's own type for a position (`Cell { col, row }` and so on) and implement [`Coord`] for it,
//! which only converts to and from the grid coordinates `(x, y)`: the top left is `(0, 0)`, x grows to the right and
//! y grows downward. For boards whose size changes by stage or generation, [`DynGrid`] holds its size as a value.
//! Which cells count as neighbors is chosen by a type that implements [`Neighborhood`]; to switch, change the one
//! line `type Adj = omochabox_kit::Four;`. Cells are always listed in **reading order** (rows from the top, each row
//! from the left), in `cells`, `around` and the rest.
//!
//! ```
//! use omochabox_kit::{Four, Grid};
//!
//! let mut g: Grid<u8, 3, 2> = Grid::filled(0);
//! g.set((1, 0), 7);
//! assert_eq!(*g.get((1, 0)), 7);
//! g[(2, 1)] = 3; // index by position
//! assert_eq!(g[(2, 1)], 3);
//! // The neighbors in 4 directions (without cells off the board, in reading order)
//! let n: Vec<(i32, i32)> = Grid::<u8, 3, 2>::neighbors::<Four, _>((0, 0)).collect();
//! assert_eq!(n, [(1, 0), (0, 1)]);
//! assert_eq!(Grid::<u8, 3, 2>::at::<(i32, i32)>(3, 0), None);
//! ```

use omochabox::__tr as tr;
use std::fmt;

/// A position type, converted to and from the grid coordinates `(x, y)`.
pub trait Coord: Copy {
    /// The grid coordinates (the top left is `(0, 0)`).
    fn xy(self) -> (i32, i32);
    /// Creates a position from grid coordinates ([`Grid`] checks the range before calling it).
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

/// Which cells count as neighbors. Implementations have only associated constants and functions, and no state.
pub trait Neighborhood {
    /// The offsets to the neighbors (in reading order).
    const OFFSETS: &'static [(i32, i32)];
    /// The distance between two points for this neighborhood (one step to a neighbor is 1).
    fn distance(a: (i32, i32), b: (i32, i32)) -> u32;
}

/// The 4 directions: up, down, left and right. The distance is the Manhattan distance.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Four;

impl Neighborhood for Four {
    const OFFSETS: &'static [(i32, i32)] = &[(0, -1), (-1, 0), (1, 0), (0, 1)];
    fn distance(a: (i32, i32), b: (i32, i32)) -> u32 {
        a.0.abs_diff(b.0) + a.1.abs_diff(b.1)
    }
}

/// The 8 directions, diagonals included. The distance is the Chebyshev distance.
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

/// A grid of width `W` and height `H` that holds one value `T` per cell (`rows[y][x]`).
///
/// It can be held as a value (`Clone`, comparison, hashing). `Debug` prints it as an array of rows.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Grid<T, const W: usize, const H: usize> {
    rows: [[T; W]; H],
}

impl<T: fmt::Debug, const W: usize, const H: usize> fmt::Debug for Grid<T, W, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.rows.fmt(f)
    }
}

/// `grid[c]` is the same as [`Grid::get`] (it panics off the board).
impl<T, C: Coord, const W: usize, const H: usize> std::ops::Index<C> for Grid<T, W, H> {
    type Output = T;
    fn index(&self, c: C) -> &T {
        self.get(c)
    }
}

/// `grid[c] = v` is the same as [`Grid::set`] (it panics off the board).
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
    /// The width.
    pub const WIDTH: usize = W;
    /// The height.
    pub const HEIGHT: usize = H;
    /// The number of cells.
    pub const LEN: usize = W * H;

    /// Sets every cell to the same value.
    pub fn filled(value: T) -> Self
    where
        T: Copy,
    {
        Grid {
            rows: [[value; W]; H],
        }
    }

    /// Creates a grid from an array of rows (`rows[y][x]`).
    pub fn from_rows(rows: [[T; W]; H]) -> Self {
        Grid { rows }
    }

    /// Creates each cell's value with a function, called in reading order.
    pub fn from_fn<C: Coord>(mut f: impl FnMut(C) -> T) -> Self {
        Grid {
            rows: core::array::from_fn(|y| {
                core::array::from_fn(|x| f(C::from_xy(x as i32, y as i32)))
            }),
        }
    }

    /// The array of rows.
    pub fn rows(&self) -> &[[T; W]; H] {
        &self.rows
    }

    /// Whether the coordinates are on the board.
    pub fn contains(x: i32, y: i32) -> bool {
        (0..W as i32).contains(&x) && (0..H as i32).contains(&y)
    }

    /// The cell at the coordinates (None if off the board).
    pub fn at<C: Coord>(x: i32, y: i32) -> Option<C> {
        Self::contains(x, y).then(|| C::from_xy(x, y))
    }

    /// The index in reading order (0..`LEN`).
    ///
    /// # Panics
    ///
    /// If the cell is off the board.
    pub fn index<C: Coord>(c: C) -> usize {
        let (x, y) = Self::checked(c);
        y * W + x
    }

    /// Creates a cell from its index in reading order.
    ///
    /// # Panics
    ///
    /// If the index is `LEN` or more.
    pub fn from_index<C: Coord>(i: usize) -> C {
        assert!(
            i < W * H,
            "{}",
            tr!(
                "index {i} is off the board ({W}×{H})",
                "番号 {i} が盤の外({W}×{H})"
            )
        );
        C::from_xy((i % W) as i32, (i / W) as i32)
    }

    /// Every cell, in reading order.
    pub fn cells<C: Coord>() -> impl Iterator<Item = C> {
        (0..W * H).map(Self::from_index)
    }

    /// The neighboring cells for `N`, without cells off the board, in the order of `N::OFFSETS` (reading order for
    /// `Four` and `Eight`).
    pub fn neighbors<N: Neighborhood, C: Coord>(c: C) -> impl Iterator<Item = C> {
        let (x, y) = c.xy();
        N::OFFSETS
            .iter()
            .filter_map(move |(dx, dy)| Self::at(x + dx, y + dy))
    }

    /// The surrounding cells: a square of radius `r` without the center and without cells off the board, in reading
    /// order.
    pub fn around<C: Coord>(c: C, r: i32) -> impl Iterator<Item = C> {
        let (x, y) = c.xy();
        (-r..=r)
            .flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy)))
            .filter(|&d| d != (0, 0))
            .filter_map(move |(dx, dy)| Self::at(x + dx, y + dy))
    }

    /// The value of a cell.
    ///
    /// # Panics
    ///
    /// If the cell is off the board.
    pub fn get<C: Coord>(&self, c: C) -> &T {
        let (x, y) = Self::checked(c);
        &self.rows[y][x]
    }

    /// The value of a cell, mutable.
    ///
    /// # Panics
    ///
    /// If the cell is off the board.
    pub fn get_mut<C: Coord>(&mut self, c: C) -> &mut T {
        let (x, y) = Self::checked(c);
        &mut self.rows[y][x]
    }

    /// Replaces the value of a cell.
    ///
    /// # Panics
    ///
    /// If the cell is off the board.
    pub fn set<C: Coord>(&mut self, c: C, value: T) {
        *self.get_mut(c) = value;
    }

    /// Swaps the values of two cells.
    ///
    /// # Panics
    ///
    /// If either cell is off the board.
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

    /// The values, in reading order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.rows.iter().flatten()
    }

    /// The values, in reading order, mutable.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.rows.iter_mut().flatten()
    }

    /// The cells whose value matches a condition, in reading order.
    pub fn positions<C: Coord>(&self, mut f: impl FnMut(&T) -> bool) -> Vec<C> {
        Self::cells::<C>().filter(|c| f(self.get(*c))).collect()
    }

    fn checked<C: Coord>(c: C) -> (usize, usize) {
        let (x, y) = c.xy();
        assert!(
            Self::contains(x, y),
            "{}",
            tr!(
                "cell ({x}, {y}) is off the board ({W}×{H})",
                "升 ({x}, {y}) が盤の外({W}×{H})"
            )
        );
        (x as usize, y as usize)
    }
}

/// A grid that holds its size as a value, for boards whose size changes by stage or generation. It holds one value
/// `T` per cell, as a single list in reading order.
///
/// It is used like [`Grid`], but reads the size from `self` (`g.contains(x, y)`, `g.index(c)` and so on).
/// `Debug` prints the size and the list of values.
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

/// Looks up by index in reading order (`g[g.index(c)]`).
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
    /// A 0×0 grid.
    fn default() -> Self {
        DynGrid {
            width: 0,
            height: 0,
            cells: Vec::new(),
        }
    }
}

impl<T> DynGrid<T> {
    /// Sets every cell to the same value.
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

    /// Creates each cell's value with a function, called in reading order.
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

    /// Creates a grid from a list of values in reading order, for example when deserializing (None unless there are
    /// `width × height` of them).
    pub fn from_vec(width: u16, height: u16, cells: Vec<T>) -> Option<Self> {
        (cells.len() == usize::from(width) * usize::from(height)).then_some(DynGrid {
            width,
            height,
            cells,
        })
    }

    /// The width.
    pub fn width(&self) -> u16 {
        self.width
    }

    /// The height.
    pub fn height(&self) -> u16 {
        self.height
    }

    /// The number of cells.
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// Whether there are no cells (the width or height is 0).
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// Whether the coordinates are on the board.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (0..i32::from(self.width)).contains(&x) && (0..i32::from(self.height)).contains(&y)
    }

    /// The cell at the coordinates (None if off the board).
    pub fn at<C: Coord>(&self, x: i32, y: i32) -> Option<C> {
        self.contains(x, y).then(|| C::from_xy(x, y))
    }

    /// The index in reading order (0..`len`).
    ///
    /// # Panics
    ///
    /// If the cell is off the board.
    pub fn index<C: Coord>(&self, c: C) -> usize {
        let (x, y) = self.checked(c);
        y * usize::from(self.width) + x
    }

    /// Creates a cell from its index in reading order.
    ///
    /// # Panics
    ///
    /// If the index is `len` or more.
    pub fn from_index<C: Coord>(&self, i: usize) -> C {
        assert!(
            i < self.len(),
            "{}",
            tr!(
                "index {i} is off the board ({}×{})",
                "番号 {i} が盤の外({}×{})",
                self.width,
                self.height
            )
        );
        let w = usize::from(self.width);
        C::from_xy((i % w) as i32, (i / w) as i32)
    }

    /// Every cell, in reading order.
    pub fn cells<C: Coord>(&self) -> impl Iterator<Item = C> + '_ {
        (0..self.len()).map(|i| self.from_index(i))
    }

    /// The neighboring cells for `N`, without cells off the board, in the order of `N::OFFSETS`.
    pub fn neighbors<N: Neighborhood, C: Coord>(&self, c: C) -> impl Iterator<Item = C> + '_ {
        let (x, y) = c.xy();
        N::OFFSETS
            .iter()
            .filter_map(move |(dx, dy)| self.at(x + dx, y + dy))
    }

    /// The surrounding cells: a square of radius `r` without the center and without cells off the board, in reading
    /// order.
    pub fn around<C: Coord>(&self, c: C, r: i32) -> impl Iterator<Item = C> + '_ {
        let (x, y) = c.xy();
        (-r..=r)
            .flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy)))
            .filter(|&d| d != (0, 0))
            .filter_map(move |(dx, dy)| self.at(x + dx, y + dy))
    }

    /// The value of a cell.
    ///
    /// # Panics
    ///
    /// If the cell is off the board.
    pub fn get<C: Coord>(&self, c: C) -> &T {
        let i = self.index(c);
        &self.cells[i]
    }

    /// The value of a cell (None if off the board).
    pub fn try_get(&self, x: i32, y: i32) -> Option<&T> {
        self.contains(x, y)
            .then(|| &self.cells[y as usize * usize::from(self.width) + x as usize])
    }

    /// The value of a cell, mutable.
    ///
    /// # Panics
    ///
    /// If the cell is off the board.
    pub fn get_mut<C: Coord>(&mut self, c: C) -> &mut T {
        let i = self.index(c);
        &mut self.cells[i]
    }

    /// Replaces the value of a cell.
    ///
    /// # Panics
    ///
    /// If the cell is off the board.
    pub fn set<C: Coord>(&mut self, c: C, value: T) {
        *self.get_mut(c) = value;
    }

    /// Swaps the values of two cells.
    ///
    /// # Panics
    ///
    /// If either cell is off the board.
    pub fn swap<C: Coord>(&mut self, a: C, b: C) {
        let (i, j) = (self.index(a), self.index(b));
        self.cells.swap(i, j);
    }

    /// The values as one list in reading order.
    pub fn as_slice(&self) -> &[T] {
        &self.cells
    }

    /// The values as one list in reading order, mutable.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.cells
    }

    /// The values, in reading order.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.cells.iter()
    }

    /// The cells whose value matches a condition, in reading order.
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
            "{}",
            tr!(
                "cell ({x}, {y}) is off the board ({}×{})",
                "升 ({x}, {y}) が盤の外({}×{})",
                self.width,
                self.height
            )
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
