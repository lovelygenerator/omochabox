//! 禁じ手の判定(K-03・K-04)を、規則の文をそのまま総当たりにした遅い判定と比べる。
//!
//! ルールの側は、置いた石から並びをたどって数える。ここでは「四 = あと1つで五になる4つの石の組」
//! 「三 = あと1つで達四になる3つの石の組」を、石の組を全部作って数える。

use std::collections::BTreeSet;

use game_boardgame_gomoku::gomoku::{Board, Foul, Point, Side, SIZE};
use omochabox_kit::Coord;
use omochabox_runtime::testing::Rng;

const AXES: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
type Stones = BTreeSet<(i32, i32)>;

struct Slow {
    black: Stones,
    white: Stones,
}

impl Slow {
    fn of(board: &Board) -> Slow {
        let of = |side| {
            Board::points()
                .filter(|&p| board.at(p) == Some(side))
                .map(Point::xy)
                .collect()
        };
        Slow {
            black: of(Side::Black),
            white: of(Side::White),
        }
    }

    fn with(&self, p: (i32, i32)) -> Slow {
        let mut black = self.black.clone();
        black.insert(p);
        Slow {
            black,
            white: self.white.clone(),
        }
    }

    fn empty(&self, p: (i32, i32)) -> bool {
        let inside = |v| (0..SIZE as i32).contains(&v);
        inside(p.0) && inside(p.1) && !self.black.contains(&p) && !self.white.contains(&p)
    }

    /// `n` 個ちょうどの切れ目のない並びで、`at` を含むもの。
    fn rows(&self, at: (i32, i32), axis: (i32, i32), n: i32) -> Vec<Stones> {
        let cell = |k: i32| (at.0 + axis.0 * k, at.1 + axis.1 * k);
        (1 - n..=0)
            .filter(|&s| (s..s + n).all(|k| self.black.contains(&cell(k))))
            .filter(|&s| {
                ![s - 1, s + n]
                    .iter()
                    .any(|&k| self.black.contains(&cell(k)))
            })
            .map(|s| (s..s + n).map(cell).collect())
            .collect()
    }

    /// `at` を含む四(石の組)と、それを五にする交点。
    fn fours(&self, at: (i32, i32), axis: (i32, i32)) -> Vec<(Stones, (i32, i32))> {
        self.added(at, axis, 5)
    }

    /// 空きに1つ足して `n` 個の並びになる、`n - 1` 個の石の組と足した交点。
    fn added(&self, at: (i32, i32), axis: (i32, i32), n: i32) -> Vec<(Stones, (i32, i32))> {
        let mut out = Vec::new();
        for k in -5..=5 {
            let e = (at.0 + axis.0 * k, at.1 + axis.1 * k);
            if self.empty(e) {
                for mut row in self.with(e).rows(at, axis, n) {
                    if row.remove(&e) {
                        out.push((row, e));
                    }
                }
            }
        }
        out
    }

    fn foul(&self, at: (i32, i32)) -> Option<Foul> {
        let next = self.with(at);
        let has = |n| AXES.iter().any(|&a| !next.rows(at, a, n).is_empty());
        if has(5) {
            return None;
        }
        if (6..=SIZE as i32).any(has) {
            return Some(Foul::Overline);
        }
        let fours: BTreeSet<Stones> = AXES
            .iter()
            .flat_map(|&a| next.fours(at, a))
            .map(|(stones, _)| stones)
            .collect();
        if fours.len() > 1 {
            return Some(Foul::DoubleFour);
        }
        let mut threes = BTreeSet::new();
        for axis in AXES {
            for (stones, e) in next.added(at, axis, 4) {
                let then = next.with(e);
                let mut four = stones.clone();
                four.insert(e);
                // 達四: その四を五にする交点が2つある
                let ways = then.fours(at, axis).iter().filter(|f| f.0 == four).count();
                let five = AXES.iter().any(|&a| !then.rows(e, a, 5).is_empty());
                if ways == 2 && !five && next.foul(e).is_none() {
                    threes.insert(stones);
                }
            }
        }
        (threes.len() > 1).then_some(Foul::DoubleThree)
    }
}

/// 黒の多い密な局面を作る。白は途切れを作るために混ぜる。
fn random(rng: &mut Rng) -> Board {
    let black = 8 + rng.below(35);
    let white = rng.below(20);
    let mut board = Board::default();
    for at in Board::points() {
        match rng.below(100) {
            r if r < black => {
                if !board.wins(game_boardgame_gomoku::gomoku::Rule::Free, Side::Black, at) {
                    board = board.placed(Side::Black, at);
                }
            }
            r if r < black + white => board = board.placed(Side::White, at),
            _ => {}
        }
    }
    board
}

#[test]
fn 禁じ手の判定が_規則の文の総当たりと一致する() {
    let seeds = std::env::var("SEEDS").map_or(100, |s| s.parse().unwrap());
    let mut seen = [0; 3];
    for seed in 1..=seeds {
        let board = random(&mut Rng::new(seed));
        let slow = Slow::of(&board);
        for at in Board::points().filter(|&at| board.at(at).is_none()) {
            let foul = board.foul(at);
            assert_eq!(foul, slow.foul(at.xy()), "種 {seed} の {at}: {board}");
            if let Some(foul) = foul {
                seen[foul as usize] += 1;
            }
        }
    }
    println!("長連・四四・三三: {seen:?}");
    assert!(seen.iter().all(|&n| n > 20), "{seen:?}");
}
