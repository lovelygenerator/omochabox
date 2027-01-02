//! A strategy matchup table ([`Matchup`]): the win rates of bots on two sides played against each other in every
//! combination, with the advantage of a side, dominated strategies and rock-paper-scissors cycles.

use omochabox::{__pick as pick, __tr as tr};
use std::fmt;

use omochabox::{RuleSet, Status};

use super::FuzzRun;

/// Who won a game, from the point of view of the row strategy (the first side).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The first side (the row strategy) won
    First,
    /// The second side (the column strategy) won
    Second,
    /// A draw (including games that did not end)
    Draw,
}

impl Side {
    /// Decides by the ranking of the ending ([`Status::ranked`]). `first` / `second` are the role names of the sides
    /// (`"red"` / `"blue"`). The side alone in first place wins; a tie or an unfinished game is a draw.
    pub fn from_ranking(status: Option<&Status>, first: &str, second: &str) -> Side {
        let top = status
            .and_then(|s| match s {
                Status::Finished { ranking, .. } => ranking.first(),
                _ => None,
            })
            .filter(|group| group.len() == 1)
            .map(|group| group[0].as_str());
        match top {
            Some(t) if t == first => Side::First,
            Some(t) if t == second => Side::Second,
            _ => Side::Draw,
        }
    }

    /// Applies [`Side::from_ranking`] to the final progress of a run.
    pub fn of<R: RuleSet>(run: &FuzzRun<R>, first: &str, second: &str) -> Side {
        Side::from_ranking(run.status.as_ref(), first, second)
    }
}

/// The record of one combination, from the point of view of the row strategy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Record {
    /// Wins
    pub wins: usize,
    /// Losses
    pub losses: usize,
    /// Draws
    pub draws: usize,
}

impl Record {
    /// The number of games.
    pub fn total(&self) -> usize {
        self.wins + self.losses + self.draws
    }

    /// The win rate in thousandths (a draw counts as half a win; rounded down). `None` if there were no games.
    pub fn rate(&self) -> Option<i64> {
        let total = self.total();
        (total > 0).then(|| ((2 * self.wins + self.draws) * 1000 / (2 * total)) as i64)
    }

    fn add(&mut self, side: Side) {
        match side {
            Side::First => self.wins += 1,
            Side::Second => self.losses += 1,
            Side::Draw => self.draws += 1,
        }
    }
}

/// A strategy matchup table. Rows are the strategies of the first side (red, the first player and so on), columns those
/// of the second side, and each cell is the record from the point of view of the row.
///
/// It only counts facts and does not decide which values are good (some games are fine with dominated strategies).
/// It covers games between two sides, not three or more.
///
/// ```ignore
/// let names = Strategy::ALL.map(Strategy::name);
/// let table = Matchup::play(&names, |red, blue| {
///     let runs = Fuzz::<Rules>::new()
///         .seeds(1..=100)
///         .policy(Match::new(Strategy::ALL[red], Strategy::ALL[blue]))
///         .stop_on_finished()
///         .run();
///     runs.iter().map(|r| Side::of(r, "red", "blue")).collect::<Vec<_>>()
/// });
/// println!("{table}");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matchup {
    names: Vec<String>,
    cells: Vec<Vec<Record>>,
}

impl Matchup {
    /// An empty table (from the names of the strategies).
    pub fn new<S: AsRef<str>>(names: &[S]) -> Self {
        let n = names.len();
        Matchup {
            names: names.iter().map(|s| s.as_ref().to_string()).collect(),
            cells: vec![vec![Record::default(); n]; n],
        }
    }

    /// Plays every combination, including a strategy against itself, with `play(row, column)` and makes the table.
    /// `play` receives the row and column numbers and returns who won each game.
    pub fn play<S, I>(names: &[S], mut play: impl FnMut(usize, usize) -> I) -> Self
    where
        S: AsRef<str>,
        I: IntoIterator<Item = Side>,
    {
        let mut table = Matchup::new(names);
        for row in 0..names.len() {
            for col in 0..names.len() {
                for side in play(row, col) {
                    table.add(row, col, side);
                }
            }
        }
        table
    }

    /// Adds one game.
    pub fn add(&mut self, row: usize, col: usize, side: Side) -> &mut Self {
        self.cells[row][col].add(side);
        self
    }

    /// The names of the strategies.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The record of row `row` against column `col`.
    pub fn record(&self, row: usize, col: usize) -> Record {
        self.cells[row][col]
    }

    /// The win rate of row `row` against column `col`, in thousandths. `None` if there were no games.
    pub fn rate(&self, row: usize, col: usize) -> Option<i64> {
        self.cells[row][col].rate()
    }

    /// The win rate of strategy `i` against an opponent, playing on either side, in thousandths.
    /// It combines the games on the first side (row `i`) and on the second side (column `i`, with the rate of the row
    /// reversed).
    pub fn rate_vs(&self, i: usize, opponent: usize) -> Option<i64> {
        let first = self.cells[i][opponent];
        let second = self.cells[opponent][i];
        let combined = Record {
            wins: first.wins + second.losses,
            losses: first.losses + second.wins,
            draws: first.draws + second.draws,
        };
        combined.rate()
    }

    /// The overall win rate of strategy `i`, in thousandths (the mean of its win rates against each opponent,
    /// [`Matchup::rate_vs`]; rounded down).
    pub fn overall(&self, i: usize) -> Option<i64> {
        let rates: Vec<i64> = (0..self.names.len())
            .filter_map(|j| self.rate_vs(i, j))
            .collect();
        (!rates.is_empty()).then(|| rates.iter().sum::<i64>() / rates.len() as i64)
    }

    /// The win rate of the first side, in thousandths (over all games, not only between the same strategy). The further from
    /// 500, the more a side is favored.
    pub fn first_side_rate(&self) -> Option<i64> {
        self.sum(|_, _| true).rate()
    }

    /// The win rate of the first side in games between the same strategy, in thousandths: the advantage of a side without the
    /// differences between strategies.
    pub fn mirror_rate(&self) -> Option<i64> {
        self.sum(|r, c| r == c).rate()
    }

    /// Pairs of a dominated strategy, `(dominated, dominating)`. `a` is dominated by `b` when, against every opponent, its win
    /// rate ([`Matchup::rate_vs`]) is at most that of `b` + `tolerance` (thousandths), and against at least one opponent it is
    /// lower by more than `tolerance`: if you can choose `b`, there is no reason to choose `a`. Opponents that cannot be
    /// compared are skipped.
    pub fn dominated(&self, tolerance: i64) -> Vec<(usize, usize)> {
        let n = self.names.len();
        let mut found = Vec::new();
        for a in 0..n {
            for b in (0..n).filter(|b| *b != a) {
                let pairs: Vec<(i64, i64)> = (0..n)
                    .filter_map(|c| Some((self.rate_vs(a, c)?, self.rate_vs(b, c)?)))
                    .collect();
                let never_better = pairs.iter().all(|(ra, rb)| *ra <= rb + tolerance);
                let sometimes_worse = pairs.iter().any(|(ra, rb)| *ra < rb - tolerance);
                if !pairs.is_empty() && never_better && sometimes_worse {
                    found.push((a, b));
                }
            }
        }
        found
    }

    /// Rock-paper-scissors cycles `(a, b, c)`: a beats b, b beats c and c beats a (a win rate above 500 + `margin`).
    /// The same cycle is returned only once, starting from the strategy with the smallest number.
    pub fn cycles(&self, margin: i64) -> Vec<(usize, usize, usize)> {
        let n = self.names.len();
        let beats = |x: usize, y: usize| self.rate_vs(x, y).is_some_and(|r| r > 500 + margin);
        let mut found = Vec::new();
        for a in 0..n {
            for b in (a + 1)..n {
                for c in (a + 1)..n {
                    if b != c && beats(a, b) && beats(b, c) && beats(c, a) {
                        found.push((a, b, c));
                    }
                }
            }
        }
        found
    }

    fn sum(&self, keep: impl Fn(usize, usize) -> bool) -> Record {
        let mut total = Record::default();
        for (r, row) in self.cells.iter().enumerate() {
            for (_, cell) in row.iter().enumerate().filter(|(c, _)| keep(r, *c)) {
                total.wins += cell.wins;
                total.losses += cell.losses;
                total.draws += cell.draws;
            }
        }
        total
    }
}

/// Writes thousandths as `12.3%` (`-` if there were no games).
fn percent(rate: Option<i64>) -> String {
    rate.map_or_else(|| "-".to_string(), |r| format!("{}.{}%", r / 10, r % 10))
}

impl fmt::Display for Matchup {
    /// The table of win rates from the point of view of the row (first side), the overall win rate of each strategy, the
    /// advantage of a side, and dominated strategies and cycles (with a tolerance of 5%).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let width = self
            .names
            .iter()
            .map(|s| s.chars().count())
            .max()
            .unwrap_or(0)
            .max(6);
        write!(f, "{:width$}", "")?;
        for name in &self.names {
            write!(f, " {name:>width$}")?;
        }
        writeln!(f, " {:>width$}", pick!("overall", "全体"))?;
        for (r, name) in self.names.iter().enumerate() {
            write!(f, "{name:width$}")?;
            for c in 0..self.names.len() {
                write!(f, " {:>width$}", percent(self.rate(r, c)))?;
            }
            writeln!(f, " {:>width$}", percent(self.overall(r)))?;
        }
        write!(
            f,
            "{}",
            tr!(
                "win rate of the first side: {} (same strategy on both sides: {})",
                "先の陣営の勝率: {}(同じ戦略どうし {})",
                percent(self.first_side_rate()),
                percent(self.mirror_rate())
            )
        )?;
        let name = |i: usize| self.names[i].as_str();
        let dominated: Vec<String> = self
            .dominated(50)
            .into_iter()
            .map(|(a, b)| format!("{} < {}", name(a), name(b)))
            .collect();
        if !dominated.is_empty() {
            write!(
                f,
                "{}",
                tr!(
                    "\ndominated strategies: {}",
                    "\n支配される戦略: {}",
                    dominated.join(" / ")
                )
            )?;
        }
        let cycles: Vec<String> = self
            .cycles(50)
            .into_iter()
            .map(|(a, b, c)| format!("{} > {} > {} > {}", name(a), name(b), name(c), name(a)))
            .collect();
        if !cycles.is_empty() {
            write!(
                f,
                "{}",
                tr!(
                    "\nrock-paper-scissors: {}",
                    "\n三すくみ: {}",
                    cycles.join(" / ")
                )
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sides(first: usize, second: usize, draw: usize) -> Vec<Side> {
        let mut v = vec![Side::First; first];
        v.extend(vec![Side::Second; second]);
        v.extend(vec![Side::Draw; draw]);
        v
    }

    /// じゃんけん: 行の手が列の手に勝てば先の勝ち、同じなら引き分け。
    fn janken() -> Matchup {
        Matchup::play(&["rock", "scissors", "paper"], |r, c| {
            let side = if r == c {
                Side::Draw
            } else if (r + 1) % 3 == c {
                Side::First
            } else {
                Side::Second
            };
            vec![side; 10]
        })
    }

    #[test]
    fn 勝率は引き分けを半分の勝ちとして千分率で数える() {
        let mut t = Matchup::new(&["a", "b"]);
        for s in sides(3, 1, 2) {
            t.add(0, 1, s);
        }
        assert_eq!(t.record(0, 1).total(), 6);
        assert_eq!(t.rate(0, 1), Some(666));
        assert_eq!(t.rate(1, 0), None);
    }

    #[test]
    fn 相手ごとの勝率は先と後の対戦を合わせる() {
        let mut t = Matchup::new(&["a", "b"]);
        for s in sides(2, 0, 0) {
            t.add(0, 1, s); // a が先で 2 勝
        }
        for s in sides(0, 2, 0) {
            t.add(1, 0, s); // b が先で 2 敗 = a が後で 2 勝
        }
        assert_eq!(t.rate_vs(0, 1), Some(1000));
        assert_eq!(t.rate_vs(1, 0), Some(0));
    }

    #[test]
    fn じゃんけんは三すくみで支配される手がない() {
        let t = janken();
        assert_eq!(t.cycles(0), vec![(0, 1, 2)]);
        assert!(t.dominated(0).is_empty());
        assert_eq!(t.overall(0), Some(500));
        assert_eq!(t.mirror_rate(), Some(500));
    }

    #[test]
    fn どの相手にも勝率が劣る戦略は支配される() {
        // strong はどの相手にも weak 以上
        let t = Matchup::play(&["strong", "weak"], |r, c| match (r, c) {
            (0, 1) => sides(8, 2, 0),
            (1, 0) => sides(2, 8, 0),
            _ => sides(5, 5, 0),
        });
        assert_eq!(t.dominated(0), vec![(1, 0)]);
        // 差が許容の内なら支配とは言わない
        assert!(t.dominated(700).is_empty());
    }

    #[test]
    fn 先の陣営の偏りを全体と同じ戦略どうしで出す() {
        let t = Matchup::play(&["a", "b"], |r, c| {
            if r == c {
                sides(7, 3, 0)
            } else {
                sides(5, 5, 0)
            }
        });
        assert_eq!(t.mirror_rate(), Some(700));
        assert_eq!(t.first_side_rate(), Some(600));
    }

    #[test]
    fn 順位の1位から勝ち負けを決め_同順位と未決着は引き分け() {
        let win = Status::finished("red_win").ranked([["red"], ["blue"]]);
        let lose = Status::finished("blue_win").ranked([["blue"], ["red"]]);
        let draw = Status::finished("draw").ranked([["red", "blue"]]);
        assert_eq!(Side::from_ranking(Some(&win), "red", "blue"), Side::First);
        assert_eq!(Side::from_ranking(Some(&lose), "red", "blue"), Side::Second);
        assert_eq!(Side::from_ranking(Some(&draw), "red", "blue"), Side::Draw);
        assert_eq!(Side::from_ranking(None, "red", "blue"), Side::Draw);
        assert_eq!(
            Side::from_ranking(Some(&Status::Running), "red", "blue"),
            Side::Draw
        );
    }

    #[test]
    fn 表は勝率と全体と三すくみを出す() {
        omochabox::Lang::En.set();
        let text = janken().to_string();
        assert!(text.contains("rock"), "{text}");
        assert!(text.contains("100.0%"), "{text}");
        assert!(
            text.contains("rock-paper-scissors: rock > scissors > paper > rock"),
            "{text}"
        );
    }
}
