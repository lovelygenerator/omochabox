//! How a game swings ([`Swing`]): counts lead changes and closeness from a record of who was ahead.

use omochabox::RuleSet;

use super::{FuzzRun, Tally};

/// A summary of how one run swung, made from the values that [`Fuzz::trace`](super::Fuzz::trace) left in
/// [`FuzzRun::trace`].
///
/// Each sample lists how far ahead each side or seat is (larger is better). The **margin** is the difference between the
/// largest and the second largest value (0 for a tie). The **leader** is the side with the largest value when the margin is
/// above `close`. When it is `close` or less, the game is close and there is no new leader (the previous one is kept), so
/// small exchanges within a close game (such as differences in production timing) do not count as lead changes.
///
/// It only counts facts and does not decide which values are good (more lead changes do not always mean more fun).
///
/// ```ignore
/// let swing = Swing::of(&run.trace, 10);
/// println!("{} lead changes / close {}%", swing.lead_changes, swing.close_percent());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Swing {
    /// How many times the lead passed to another side (the first time a leader appears does not count)
    pub lead_changes: u32,
    /// The number of the sample where the lead last changed (from 0; `None` if it never did)
    pub last_change: Option<usize>,
    /// The largest margin
    pub max_margin: i64,
    /// The number of samples with a margin of `close` or less
    pub close: usize,
    /// The most the final leader was behind along the way (the largest value of the other sides − its own; 0 if it was never
    /// behind). 0 if there was no leader at the end
    pub comeback: i64,
    /// The margin of each sample (the leader − the second)
    pub margins: Vec<i64>,
}

impl Swing {
    /// Makes it from a list of values. `close` is the largest margin considered close (at this value or less, the sample counts
    /// as close and decides no leader). With 0, only ties are close.
    pub fn of(trace: &[Vec<i64>], close: i64) -> Self {
        let mut leader: Option<usize> = None;
        let mut lead_changes = 0;
        let mut last_change = None;
        let mut margins = Vec::with_capacity(trace.len());
        for (i, values) in trace.iter().enumerate() {
            let (top, margin) = top_and_margin(values);
            margins.push(margin);
            if let Some(top) = top.filter(|_| margin > close) {
                if leader.is_some_and(|l| l != top) {
                    lead_changes += 1;
                    last_change = Some(i);
                }
                leader = Some(top);
            }
        }
        let comeback = leader.map_or(0, |l| {
            trace
                .iter()
                .filter_map(|values| {
                    let own = *values.get(l)?;
                    let others = values
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != l)
                        .map(|(_, v)| *v)
                        .max()?;
                    Some(others - own)
                })
                .max()
                .unwrap_or(0)
                .max(0)
        });
        Swing {
            lead_changes,
            last_change,
            max_margin: margins.iter().copied().max().unwrap_or(0),
            close: margins.iter().filter(|m| **m <= close).count(),
            comeback,
            margins,
        }
    }

    /// The number of samples.
    pub fn samples(&self) -> usize {
        self.margins.len()
    }

    /// The share of close samples, in percent (rounded down; 0 if there are no samples).
    pub fn close_percent(&self) -> i64 {
        percent(self.close, self.samples())
    }

    /// When the lead last changed, in percent of the whole (rounded down). `None` if it never did.
    pub fn last_change_percent(&self) -> Option<i64> {
        let last = self.samples().saturating_sub(1);
        self.last_change.map(|i| percent(i, last))
    }

    /// The margin at `p` % (0 to 100) of the whole (the sample number is rounded down). 0 if there are no samples.
    pub fn margin_at(&self, p: u8) -> i64 {
        let last = self.samples().saturating_sub(1);
        let i = last * usize::from(p.min(100)) / 100;
        self.margins.get(i).copied().unwrap_or(0)
    }

    /// Adds this to a tally, under the names `lead_changes` / `last_change_pct` (only runs where the lead changed) /
    /// `max_margin` / `close_pct` / `comeback` / `margin_p25` / `margin_p50` / `margin_p75` / `margin_end`.
    pub fn record(&self, tally: &mut Tally) {
        tally.value("lead_changes", i64::from(self.lead_changes));
        if let Some(p) = self.last_change_percent() {
            tally.value("last_change_pct", p);
        }
        tally.value("max_margin", self.max_margin);
        tally.value("close_pct", self.close_percent());
        tally.value("comeback", self.comeback);
        for (name, p) in [
            ("margin_p25", 25),
            ("margin_p50", 50),
            ("margin_p75", 75),
            ("margin_end", 100),
        ] {
            tally.value(name, self.margin_at(p));
        }
    }
}

impl Tally {
    /// Adds the swings ([`Swing`]) of each run to the tally (runs recorded with `trace`; others add nothing).
    /// `close` is the largest margin considered close.
    ///
    /// ```ignore
    /// let mut tally = Tally::of(&runs);
    /// tally.swings(&runs, 10);
    /// println!("{tally}");
    /// ```
    pub fn swings<R: RuleSet>(&mut self, runs: &[FuzzRun<R>], close: i64) -> &mut Self {
        for run in runs.iter().filter(|r| !r.trace.is_empty()) {
            Swing::of(&run.trace, close).record(self);
        }
        self
    }
}

/// The position of the sole largest value (`None` for a tie), and the difference between the largest and the second.
fn top_and_margin(values: &[i64]) -> (Option<usize>, i64) {
    let mut best: Option<(usize, i64)> = None;
    let mut second: Option<i64> = None;
    for (i, v) in values.iter().copied().enumerate() {
        match best {
            Some((_, b)) if v <= b => second = Some(second.map_or(v, |s| s.max(v))),
            Some((_, b)) => {
                second = Some(b);
                best = Some((i, v));
            }
            None => best = Some((i, v)),
        }
    }
    match (best, second) {
        (Some((i, b)), Some(s)) if b > s => (Some(i), b - s),
        (Some(_), Some(_)) => (None, 0),
        // 陣営が1つ以下: 首位も差もない
        _ => (None, 0),
    }
}

fn percent(n: usize, total: usize) -> i64 {
    (n * 100).checked_div(total).map_or(0, |p| p as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(rows: &[&[i64]]) -> Vec<Vec<i64>> {
        rows.iter().map(|r| r.to_vec()).collect()
    }

    #[test]
    fn 首位が入れ替わった回数と最後に替わった時期を数える() {
        let s = Swing::of(&t(&[&[0, 0], &[5, 0], &[5, 8], &[9, 7], &[9, 9]]), 0);
        assert_eq!(s.lead_changes, 2);
        assert_eq!(s.last_change, Some(3));
        assert_eq!(s.last_change_percent(), Some(75));
        assert_eq!(s.margins, vec![0, 5, 3, 2, 0]);
        assert_eq!(s.max_margin, 5);
    }

    #[test]
    fn 同点は首位なしとして直前の首位を引き継ぐ() {
        // 赤 → 同点 → 赤: 逆転ではない
        let s = Swing::of(&t(&[&[3, 1], &[3, 3], &[4, 3]]), 0);
        assert_eq!(s.lead_changes, 0);
        assert_eq!(s.last_change_percent(), None);
    }

    #[test]
    fn 接戦の中での入れ替わりは逆転と数えない() {
        // 差 1 の入れ替わりは接戦(close = 1)の中
        let s = Swing::of(&t(&[&[5, 0], &[5, 6], &[5, 4], &[9, 4], &[2, 9]]), 1);
        assert_eq!(s.lead_changes, 1);
        assert_eq!(s.last_change, Some(4));
    }

    #[test]
    fn 接戦の割合は差が閾値以下の標本の割合() {
        let s = Swing::of(&t(&[&[0, 0], &[2, 0], &[10, 0], &[3, 0]]), 2);
        assert_eq!(s.close, 2);
        assert_eq!(s.close_percent(), 50);
    }

    #[test]
    fn 最後の首位が途中で最も負けていた差を逆転の幅とする() {
        let s = Swing::of(&t(&[&[0, 0], &[0, 7], &[3, 4], &[6, 4]]), 0);
        assert_eq!(s.comeback, 7);
        // 首位のまま逃げ切ったら 0
        let s = Swing::of(&t(&[&[1, 0], &[5, 0]]), 0);
        assert_eq!(s.comeback, 0);
    }

    #[test]
    fn 三人以上では単独の最大を首位とし差は2番目との差() {
        let s = Swing::of(&t(&[&[1, 4, 2], &[6, 4, 6], &[7, 4, 6]]), 0);
        assert_eq!(s.margins, vec![2, 0, 1]);
        assert_eq!(s.lead_changes, 1); // p2 → (同点) → p1
    }

    #[test]
    fn 時点ごとの差を割合で引く() {
        let s = Swing::of(&t(&[&[0, 0], &[1, 0], &[2, 0], &[3, 0], &[4, 0]]), 0);
        assert_eq!(
            [0, 25, 50, 75, 100].map(|p| s.margin_at(p)),
            [0, 1, 2, 3, 4]
        );
    }

    #[test]
    fn 空や陣営が1つの列でも落ちない() {
        let s = Swing::of(&[], 0);
        assert_eq!((s.samples(), s.close_percent(), s.margin_at(50)), (0, 0, 0));
        let s = Swing::of(&t(&[&[3], &[5]]), 0);
        assert_eq!((s.lead_changes, s.max_margin), (0, 0));
    }

    #[test]
    fn 集計に名前つきの値として足す() {
        let mut tally = Tally::new();
        Swing::of(&t(&[&[0, 0], &[5, 0], &[5, 8]]), 1).record(&mut tally);
        assert_eq!(tally.stats("lead_changes").unwrap().max, 1);
        assert_eq!(tally.stats("last_change_pct").unwrap().max, 100);
        assert_eq!(tally.stats("comeback").unwrap().max, 5);
        assert_eq!(tally.stats("margin_end").unwrap().max, 3);
    }
}
