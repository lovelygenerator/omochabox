//! Strategy matchups for three or more players ([`Seating`]): plays tables with a strategy assigned to each seat, and counts
//! the first-place rate and mean place of each strategy, the first-place rate of each seat (the advantage of a seat), and
//! pairwise comparisons ([`Matchup`]).

use omochabox::__tr as tr;
use std::fmt;

use omochabox::{RuleSet, Status};

use super::{FuzzRun, Matchup, Side};

/// The places at one table: groups of seat numbers (from 0), best first, with ties in the same group.
pub type Placing = Vec<Vec<usize>>;

/// The unit for splitting a first place in integers (divisible by ties of 1 to 16 players).
const SHARE: u64 = 720_720;

/// The counts of one strategy or one seat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Count {
    /// How many times it appeared
    games: u64,
    /// First places (ties split them; in units of `SHARE`)
    wins: u64,
    /// Twice the sum of its places (ties get the mean place; first place = 1)
    places2: u64,
}

impl Count {
    fn win_rate(&self) -> Option<i64> {
        (self.games > 0).then(|| (self.wins * 1000 / (SHARE * self.games)) as i64)
    }

    fn mean_place_x100(&self) -> Option<i64> {
        (self.games > 0).then(|| (self.places2 * 50 / self.games) as i64)
    }
}

/// Strategy matchups at tables of three or more. It plays tables with a strategy assigned to each seat (a lineup) and adds
/// up the places.
///
/// - The first-place rate (ties split it) and mean place of each strategy. If all is fair, the rate is 1 / the number of
///   seats
/// - The first-place rate of each seat (the advantage of a seat, whatever the strategy)
/// - Pairwise comparisons: a [`Matchup`] that compares the places of two seats at the same table (row = the strategy in the
///   earlier seat; the better place wins). Use it to see dominated strategies and cycles
///
/// It only counts facts and does not decide which values are good. For games between two sides, use [`Matchup`] directly.
/// In the display of `pairwise`, "win rate of the first side" is how often the earlier seat placed above the later one.
///
/// ```ignore
/// let names = ["builder", "random"];
/// let seats = ["p1", "p2", "p3", "p4"];
/// let table = Seating::play(&names, seats.len(), Seating::every_lineup(2, 4), |lineup| {
///     Fuzz::<Rules>::from_start(start(4))
///         .policy(Lineup::new(lineup))
///         .stop_on_finished()
///         .run()
///         .iter()
///         .map(|r| Seating::placing(r, &seats))
///         .collect::<Vec<_>>()
/// });
/// println!("{table}");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seating {
    names: Vec<String>,
    strategies: Vec<Count>,
    seats: Vec<Count>,
    pairwise: Matchup,
    games: u64,
}

impl Seating {
    /// An empty count (from the names of the strategies and the number of seats).
    pub fn new<S: AsRef<str>>(names: &[S], seats: usize) -> Self {
        Seating {
            names: names.iter().map(|s| s.as_ref().to_string()).collect(),
            strategies: vec![Count::default(); names.len()],
            seats: vec![Count::default(); seats],
            pairwise: Matchup::new(names),
            games: 0,
        }
    }

    /// Calls `play(lineup)` for each of `lineups` and adds the places it returns. A lineup has a strategy number per seat.
    pub fn play<S, I>(
        names: &[S],
        seats: usize,
        lineups: impl IntoIterator<Item = Vec<usize>>,
        mut play: impl FnMut(&[usize]) -> I,
    ) -> Self
    where
        S: AsRef<str>,
        I: IntoIterator<Item = Placing>,
    {
        let mut table = Seating::new(names, seats);
        for lineup in lineups {
            for placing in play(&lineup) {
                table.add(&lineup, &placing);
            }
        }
        table
    }

    /// Every lineup that assigns `strategies` strategies to `seats` seats, with repetition (strategies to the power of seats).
    pub fn every_lineup(strategies: usize, seats: usize) -> Vec<Vec<usize>> {
        let mut all = vec![Vec::new()];
        for _ in 0..seats {
            all = all
                .into_iter()
                .flat_map(|l| {
                    (0..strategies).map(move |s| {
                        let mut l = l.clone();
                        l.push(s);
                        l
                    })
                })
                .collect();
        }
        all
    }

    /// The lineup with only the strategy `baseline`, and the lineups with one other strategy in one seat and the baseline in
    /// the rest. There are few of them: 1 + (strategies − 1) × seats.
    pub fn against(strategies: usize, seats: usize, baseline: usize) -> Vec<Vec<usize>> {
        let mut all = vec![vec![baseline; seats]];
        for s in (0..strategies).filter(|s| *s != baseline) {
            for seat in 0..seats {
                let mut l = vec![baseline; seats];
                l[seat] = s;
                all.push(l);
            }
        }
        all
    }

    /// Makes the places from the ranking of the ending ([`Status::ranked`]). `seats` are the role names, in seat order.
    /// Seats missing from the ranking go into one last group, and if the game did not end everyone ties.
    pub fn placing_of(status: Option<&Status>, seats: &[&str]) -> Placing {
        let ranking = match status {
            Some(Status::Finished { ranking, .. }) => ranking.as_slice(),
            _ => &[],
        };
        let mut placing: Placing = ranking
            .iter()
            .map(|group| {
                group
                    .iter()
                    .filter_map(|name| seats.iter().position(|s| s == name))
                    .collect::<Vec<_>>()
            })
            .filter(|g| !g.is_empty())
            .collect();
        let rest: Vec<usize> = (0..seats.len())
            .filter(|i| !placing.iter().any(|g| g.contains(i)))
            .collect();
        if !rest.is_empty() {
            placing.push(rest);
        }
        placing
    }

    /// Applies [`Seating::placing_of`] to the final progress of a run.
    pub fn placing<R: RuleSet>(run: &FuzzRun<R>, seats: &[&str]) -> Placing {
        Seating::placing_of(run.status.as_ref(), seats)
    }

    /// Adds one table. `lineup` has the strategy number of each seat, and `placing` the places.
    pub fn add(&mut self, lineup: &[usize], placing: &Placing) -> &mut Self {
        self.games += 1;
        let mut rank = vec![usize::MAX; lineup.len()];
        let mut position = 1;
        for (r, group) in placing.iter().enumerate() {
            let size = group.len() as u64;
            for &seat in group.iter().filter(|s| **s < lineup.len()) {
                rank[seat] = r;
                let win = if r == 0 { SHARE / size } else { 0 };
                // 同順位の組の平均の順位の2倍: 2 × 先頭 + (人数 − 1)
                let places2 = 2 * position + size - 1;
                for count in [&mut self.strategies[lineup[seat]], &mut self.seats[seat]] {
                    count.games += 1;
                    count.wins += win;
                    count.places2 += places2;
                }
            }
            position += size;
        }
        for i in 0..lineup.len() {
            for j in (i + 1)..lineup.len() {
                let side = match rank[i].cmp(&rank[j]) {
                    std::cmp::Ordering::Less => Side::First,
                    std::cmp::Ordering::Greater => Side::Second,
                    std::cmp::Ordering::Equal => Side::Draw,
                };
                self.pairwise.add(lineup[i], lineup[j], side);
            }
        }
        self
    }

    /// The number of tables.
    pub fn games(&self) -> u64 {
        self.games
    }

    /// The names of the strategies.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// How many times strategy `s` appeared, counted by seats (2 if it took two seats at one table).
    pub fn appearances(&self, s: usize) -> u64 {
        self.strategies[s].games
    }

    /// The first-place rate of strategy `s`, in thousandths (ties split it). `None` if it never appeared.
    pub fn win_rate(&self, s: usize) -> Option<i64> {
        self.strategies[s].win_rate()
    }

    /// 100 times the mean place of strategy `s` (first place = 100; ties get the mean place). `None` if it never appeared.
    pub fn mean_place_x100(&self, s: usize) -> Option<i64> {
        self.strategies[s].mean_place_x100()
    }

    /// The first-place rate of `seat` (from 0), in thousandths: the advantage of a seat, whatever the strategy.
    pub fn seat_rate(&self, seat: usize) -> Option<i64> {
        self.seats[seat].win_rate()
    }

    /// Pairwise comparisons (row = the strategy in the earlier seat; the better place wins, and ties are draws).
    pub fn pairwise(&self) -> &Matchup {
        &self.pairwise
    }
}

fn percent(rate: Option<i64>) -> String {
    rate.map_or_else(|| "-".to_string(), |r| format!("{}.{}%", r / 10, r % 10))
}

fn place(x100: Option<i64>) -> String {
    x100.map_or_else(
        || "-".to_string(),
        |p| format!("{}.{:02}", p / 100, p % 100),
    )
}

impl fmt::Display for Seating {
    /// The appearances, first-place rate and mean place of each strategy, the first-place rate of each seat, and the pairwise
    /// comparisons.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.seats.len();
        let fair = (n > 0).then(|| 1000 / n as i64);
        writeln!(
            f,
            "{}",
            tr!(
                "{} tables, {n} seats (a fair first-place rate is {})",
                "{} 卓・{n} 席(公平なら1位率 {})",
                self.games,
                percent(fair)
            )
        )?;
        let width = self
            .names
            .iter()
            .map(|s| s.chars().count())
            .max()
            .unwrap_or(0)
            .max(6);
        for (s, name) in self.names.iter().enumerate() {
            writeln!(
                f,
                "{}",
                tr!(
                    "{name:width$} seats {:>6} / first place {:>6} / mean place {}",
                    "{name:width$} 出場 {:>6} / 1位率 {:>6} / 平均順位 {}",
                    self.appearances(s),
                    percent(self.win_rate(s)),
                    place(self.mean_place_x100(s))
                )
            )?;
        }
        let seats: Vec<String> = (0..n)
            .map(|i| format!("{} {}", i + 1, percent(self.seat_rate(i))))
            .collect();
        writeln!(
            f,
            "{}",
            tr!(
                "first-place rate per seat: {}",
                "席ごとの1位率: {}",
                seats.join(" / ")
            )
        )?;
        writeln!(
            f,
            "{}",
            tr!(
                "pairwise (row = the strategy in the earlier seat; the better place wins):",
                "2人ずつの比べ(行 = 前の席の作戦。順位が上なら勝ち):"
            )
        )?;
        write!(f, "{}", self.pairwise)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 並びはすべての割り当てと基準に1人ずつ置いたものを作れる() {
        assert_eq!(Seating::every_lineup(2, 3).len(), 8);
        assert_eq!(
            Seating::every_lineup(2, 2),
            vec![vec![0, 0], vec![0, 1], vec![1, 0], vec![1, 1]]
        );
        assert_eq!(
            Seating::against(3, 2, 0),
            vec![vec![0, 0], vec![1, 0], vec![0, 1], vec![2, 0], vec![0, 2]]
        );
    }

    #[test]
    fn 順位は決着の順位から作り_未決着は全員同順位() {
        let seats = ["p1", "p2", "p3"];
        let done = Status::finished("p2_win").ranked([vec!["p2"], vec!["p1", "p3"]]);
        assert_eq!(
            Seating::placing_of(Some(&done), &seats),
            vec![vec![1], vec![0, 2]]
        );
        // 順位にない席は最後にまとめる
        let partial = Status::finished("p3_win").ranked([["p3"]]);
        assert_eq!(
            Seating::placing_of(Some(&partial), &seats),
            vec![vec![2], vec![0, 1]]
        );
        assert_eq!(Seating::placing_of(None, &seats), vec![vec![0, 1, 2]]);
    }

    #[test]
    fn 一位率は同順位で分け合い_平均順位は同順位の平均() {
        let mut t = Seating::new(&["a", "b"], 3);
        // a が単独1位、b 2人が同順位で2位(順位 2.5)
        t.add(&[0, 1, 1], &vec![vec![0], vec![1, 2]]);
        // 3人同順位
        t.add(&[0, 1, 1], &vec![vec![0, 1, 2]]);
        assert_eq!(t.games(), 2);
        assert_eq!(t.appearances(0), 2);
        assert_eq!(t.appearances(1), 4);
        assert_eq!(t.win_rate(0), Some(666)); // (1 + 1/3) / 2
        assert_eq!(t.win_rate(1), Some(166)); // (0 + 0 + 1/3 + 1/3) / 4
        assert_eq!(t.mean_place_x100(0), Some(150)); // (1 + 2) / 2
        assert_eq!(t.mean_place_x100(1), Some(225)); // (2.5 + 2.5 + 2 + 2) / 4
        assert_eq!(t.seat_rate(0), Some(666));
    }

    #[test]
    fn 二人ずつの比べは同じ卓の席の順位を前の席から見て数える() {
        let mut t = Seating::new(&["a", "b"], 3);
        // 席1 = b(2位)、席2 = a(1位)、席3 = b(3位)
        t.add(&[1, 0, 1], &vec![vec![1], vec![0], vec![2]]);
        let m = t.pairwise();
        // 席1(b) 対 席2(a): a が上 → (b, a) の負け
        assert_eq!(m.record(1, 0).losses, 1);
        // 席1(b) 対 席3(b): 前の席が上
        assert_eq!(m.record(1, 1).wins, 1);
        // 席2(a) 対 席3(b): a が上
        assert_eq!(m.record(0, 1).wins, 1);
        assert_eq!(m.rate_vs(0, 1), Some(1000)); // a は b に2勝
    }

    #[test]
    fn 表は作戦と席と二人ずつの比べを出す() {
        omochabox::Lang::En.set();
        let t = Seating::play(&["strong", "weak"], 3, Seating::every_lineup(2, 3), |l| {
            // strong が先の席ほど上、weak はその後(同じ作戦どうしは席の順)
            let mut order: Vec<usize> = (0..l.len()).collect();
            order.sort_by_key(|&i| (l[i], i));
            vec![order.into_iter().map(|i| vec![i]).collect::<Placing>()]
        });
        let text = t.to_string();
        assert!(
            text.contains("8 tables, 3 seats (a fair first-place rate is 33.3%)"),
            "{text}"
        );
        assert!(
            text.contains("dominated strategies: weak < strong"),
            "{text}"
        );
        assert!(t.win_rate(0) > t.win_rate(1));
        assert!(t.seat_rate(0) > t.seat_rate(2));
    }
}
