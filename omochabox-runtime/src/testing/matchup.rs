//! 戦略の総当たり表([`Matchup`]): 2つの陣営の遊び手を総当たりで戦わせた勝率の行列と、
//! 先手の偏り・支配される戦略・三すくみを数える。

use std::fmt;

use omochabox::{RuleSet, Status};

use super::FuzzRun;

/// 1回の対戦の勝ち負け(行の戦略 = 先の陣営から見て)。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// 先の陣営(行の戦略)の勝ち
    First,
    /// 後の陣営(列の戦略)の勝ち
    Second,
    /// 引き分け(決着しなかった実行も含める)
    Draw,
}

impl Side {
    /// 決着の順位([`Status::ranked`])から決める。`first` / `second` は陣営の役割の名前(`"red"` / `"blue"`)。
    /// 単独で1位の陣営の勝ち、同順位や決着していなければ引き分け。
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

    /// [`Side::from_ranking`] を実行の最後の進行の状態に当てる。
    pub fn of<R: RuleSet>(run: &FuzzRun<R>, first: &str, second: &str) -> Side {
        Side::from_ranking(run.status.as_ref(), first, second)
    }
}

/// 1つの組み合わせの戦績(行の戦略から見て)。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Record {
    /// 勝ち
    pub wins: usize,
    /// 負け
    pub losses: usize,
    /// 引き分け
    pub draws: usize,
}

impl Record {
    /// 対戦の数。
    pub fn total(&self) -> usize {
        self.wins + self.losses + self.draws
    }

    /// 勝率の千分率(引き分けは半分の勝ちとして数える。切り捨て)。対戦がなければ `None`。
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

/// 戦略の総当たり表。行が先の陣営(赤・先手など)、列が後の陣営の戦略で、各ますは行から見た戦績。
///
/// 数えるのは事実だけで、どの値を良しとするかは決めない(支配される戦略があってもよいゲームもある)。
/// 2つの陣営の対戦を扱う(3人以上は対象外)。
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
    /// 空の表(戦略の名前の並び)。
    pub fn new<S: AsRef<str>>(names: &[S]) -> Self {
        let n = names.len();
        Matchup {
            names: names.iter().map(|s| s.as_ref().to_string()).collect(),
            cells: vec![vec![Record::default(); n]; n],
        }
    }

    /// すべての組み合わせ(同じ戦略どうしを含む)を `play(行, 列)` で戦わせて表を作る。
    /// `play` は行の番号・列の番号を受け取り、対戦ごとの勝ち負けを返す。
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

    /// 1回の対戦を足す。
    pub fn add(&mut self, row: usize, col: usize, side: Side) -> &mut Self {
        self.cells[row][col].add(side);
        self
    }

    /// 戦略の名前。
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// 行 `row` 対 列 `col` の戦績。
    pub fn record(&self, row: usize, col: usize) -> Record {
        self.cells[row][col]
    }

    /// 行 `row` 対 列 `col` の勝率(千分率)。対戦がなければ `None`。
    pub fn rate(&self, row: usize, col: usize) -> Option<i64> {
        self.cells[row][col].rate()
    }

    /// 戦略 `i` が先でも後でも戦ったときの、相手ごとの勝率(千分率)。
    /// 先のとき(行 `i`)と後のとき(列 `i`。行から見た勝率を反転)の対戦を合わせる。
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

    /// 戦略 `i` の全体の勝率(千分率。相手ごとの勝率 [`Matchup::rate_vs`] の平均。切り捨て)。
    pub fn overall(&self, i: usize) -> Option<i64> {
        let rates: Vec<i64> = (0..self.names.len())
            .filter_map(|j| self.rate_vs(i, j))
            .collect();
        (!rates.is_empty()).then(|| rates.iter().sum::<i64>() / rates.len() as i64)
    }

    /// 先の陣営の勝率(千分率。全対戦の合計。同じ戦略どうしに限らない)。500 から離れるほど陣営の偏り。
    pub fn first_side_rate(&self) -> Option<i64> {
        self.sum(|_, _| true).rate()
    }

    /// 同じ戦略どうしの対戦だけの、先の陣営の勝率(千分率)。戦略の差を除いた陣営の偏り。
    pub fn mirror_rate(&self) -> Option<i64> {
        self.sum(|r, c| r == c).rate()
    }

    /// 支配される戦略の組 `(支配される, 支配する)`。どの相手に対しても `a` の勝率([`Matchup::rate_vs`])が
    /// `b` の勝率 + `tolerance`(千分率)以下で、少なくとも1つの相手で `tolerance` を超えて下回るとき、
    /// `a` は `b` に支配される(`b` を選べば `a` を選ぶ理由がない)。比べられない相手は飛ばす。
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

    /// 三すくみ `(a, b, c)`: a が b に、b が c に、c が a に勝ち越す(勝率が 500 + `margin` を超える)。
    /// 同じ巡回は番号の最も小さい戦略から始まる1組だけを返す。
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

/// 千分率を `12.3%` の形にする(対戦がなければ `-`)。
fn percent(rate: Option<i64>) -> String {
    rate.map_or_else(|| "-".to_string(), |r| format!("{}.{}%", r / 10, r % 10))
}

impl fmt::Display for Matchup {
    /// 行(先)から見た勝率の表、戦略ごとの全体の勝率、陣営の偏り、支配と三すくみ(誤差の目安 5%)。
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
        writeln!(f, " {:>width$}", "全体")?;
        for (r, name) in self.names.iter().enumerate() {
            write!(f, "{name:width$}")?;
            for c in 0..self.names.len() {
                write!(f, " {:>width$}", percent(self.rate(r, c)))?;
            }
            writeln!(f, " {:>width$}", percent(self.overall(r)))?;
        }
        write!(
            f,
            "先の陣営の勝率: {}(同じ戦略どうし {})",
            percent(self.first_side_rate()),
            percent(self.mirror_rate())
        )?;
        let name = |i: usize| self.names[i].as_str();
        let dominated: Vec<String> = self
            .dominated(50)
            .into_iter()
            .map(|(a, b)| format!("{} < {}", name(a), name(b)))
            .collect();
        if !dominated.is_empty() {
            write!(f, "\n支配される戦略: {}", dominated.join(" / "))?;
        }
        let cycles: Vec<String> = self
            .cycles(50)
            .into_iter()
            .map(|(a, b, c)| format!("{} > {} > {} > {}", name(a), name(b), name(c), name(a)))
            .collect();
        if !cycles.is_empty() {
            write!(f, "\n三すくみ: {}", cycles.join(" / "))?;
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
        let text = janken().to_string();
        assert!(text.contains("rock"), "{text}");
        assert!(text.contains("100.0%"), "{text}");
        assert!(
            text.contains("三すくみ: rock > scissors > paper > rock"),
            "{text}"
        );
    }
}
