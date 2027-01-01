//! 展開の推移([`Swing`]): 途中の優勢度の列から、逆転・接戦の度合いを数える。

use omochabox::RuleSet;

use super::{FuzzRun, Tally};

/// 1回の実行の展開の推移の要約。[`Fuzz::trace`](super::Fuzz::trace) が残した値の列
/// ([`FuzzRun::trace`])から作る。
///
/// 各標本は陣営・席ごとの優勢度の並び(大きいほど優勢)。**差**は最大と2番目の値の差(同点なら 0)。
/// **首位**は差が `close` を超えて最大の陣営で、差が `close` 以下(接戦)のときは首位なし(直前の首位を
/// 引き継ぐ)。接戦の中での細かな入れ替わり(生産の時差など)は逆転と数えない。
///
/// 数えるのは事実だけで、どの値を良しとするかは決めない(逆転が多いほど面白いとは限らない)。
///
/// ```ignore
/// let swing = Swing::of(&run.trace, 10);
/// println!("逆転 {} 回 / 接戦 {}%", swing.lead_changes, swing.close_percent());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Swing {
    /// 首位が別の陣営に替わった回数(最初に首位が決まったときは数えない)
    pub lead_changes: u32,
    /// 最後に首位が替わった標本の番号(0始まり。替わらなければ `None`)
    pub last_change: Option<usize>,
    /// 差の最大
    pub max_margin: i64,
    /// 差が `close` 以下だった標本の数
    pub close: usize,
    /// 最後の首位が、途中で最も負けていた差(ほかの陣営の最大 − 最後の首位の値。負けていなければ 0)。
    /// 最後まで首位が決まらなければ 0
    pub comeback: i64,
    /// 標本ごとの差(首位 − 2番目)
    pub margins: Vec<i64>,
}

impl Swing {
    /// 値の列から作る。`close` は「接戦」と見なす差の上限(この値以下を接戦として数え、首位を決めない)。
    /// 0 なら同点だけが接戦。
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

    /// 標本の数。
    pub fn samples(&self) -> usize {
        self.margins.len()
    }

    /// 接戦だった標本の割合(百分率。切り捨て。標本がなければ 0)。
    pub fn close_percent(&self) -> i64 {
        percent(self.close, self.samples())
    }

    /// 最後に首位が替わった時期(全体に対する百分率。切り捨て)。替わらなければ `None`。
    pub fn last_change_percent(&self) -> Option<i64> {
        let last = self.samples().saturating_sub(1);
        self.last_change.map(|i| percent(i, last))
    }

    /// 全体の `p` %(0〜100)の時点の差(標本の番号は切り捨て)。標本がなければ 0。
    pub fn margin_at(&self, p: u8) -> i64 {
        let last = self.samples().saturating_sub(1);
        let i = last * usize::from(p.min(100)) / 100;
        self.margins.get(i).copied().unwrap_or(0)
    }

    /// 集計に足す。値の名前は `lead_changes` / `last_change_pct`(替わった実行だけ)/ `max_margin` /
    /// `close_pct` / `comeback` / `margin_p25` / `margin_p50` / `margin_p75` / `margin_end`。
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
    /// 各実行の展開の推移([`Swing`])を集計に足す(`trace` を記録した実行。記録がなければ足さない)。
    /// `close` は接戦と見なす差の上限。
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

/// 単独の最大の位置(同点なら `None`)と、最大と2番目の差。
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
