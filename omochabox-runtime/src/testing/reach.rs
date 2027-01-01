//! 状態の到達数([`Reach`]): 遊び手の実行で到達した異なる状態の数と、実行を足すごとの増え方。

use std::collections::BTreeSet;
use std::fmt;

use omochabox::RuleSet;

use super::{FuzzRun, Stats, Tally};

/// 1回の実行で到達した状態の数の値の名前(内部の集計用)。
const STATES: &str = "states";

/// 遊び手の実行で到達した状態の広がり: 全実行で到達した異なる状態の数、1回の実行あたりの数の分布、
/// 実行を足すごとの累計(頭打ちになっているか)。[`Fuzz::reach`](super::Fuzz::reach) で記録した実行から数える。
///
/// 状態の同一性は `reach` に渡した表記のハッシュ(FNV-1a 64bit)で決める。ハッシュの衝突は数に入れない
/// (異なる状態が 1 億あっても衝突の見込みは 1/3,000 ほど)。
/// 数えるのは事実だけで、どの値を良しとするかは決めない。小さなルールで到達できる状態を総当たりで
/// 求めるなら [`Diagram::state_count`](crate::diagram::Diagram::state_count)。
///
/// ```ignore
/// let runs = Fuzz::<Rules>::from_start(start(2))
///     .seeds(1..=200)
///     .policy(Builders)
///     .reach(|g: &Game| format!("{:?}", view(g, None)))
///     .stop_on_finished()
///     .run();
/// let reach = Reach::of(&runs);
/// println!("{reach}");               // 到達した状態 … / 1回あたり … / 最後の 20 回で新しい状態を見つけた実行 …
/// assert!(reach.distinct() > 1_000);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
    runs: usize,
    growth: Vec<usize>,
    per_run: Tally,
}

impl Reach {
    /// 実行の集まりから数える。実行の順(シードの順)に足していき、累計を記録する。
    pub fn of<R: RuleSet>(runs: &[FuzzRun<R>]) -> Self {
        let mut seen: BTreeSet<u64> = BTreeSet::new();
        let mut growth = Vec::with_capacity(runs.len());
        let mut per_run = Tally::new();
        for run in runs {
            seen.extend(run.reached.iter().copied());
            growth.push(seen.len());
            per_run.value(STATES, run.reached.len() as i64);
        }
        Reach {
            runs: runs.len(),
            growth,
            per_run,
        }
    }

    /// 数えた実行の数。
    pub fn runs(&self) -> usize {
        self.runs
    }

    /// 全実行で到達した異なる状態の数。
    pub fn distinct(&self) -> usize {
        self.growth.last().copied().unwrap_or(0)
    }

    /// 1回の実行で到達した異なる状態の数の要約。実行がなければ `None`。
    pub fn per_run(&self) -> Option<Stats> {
        self.per_run.stats(STATES)
    }

    /// 実行を1つ足すごとの、異なる状態の数の累計(実行の順)。増え方が鈍れば、遊び手の届く範囲を
    /// ほぼ見尽くしている。
    pub fn growth(&self) -> &[usize] {
        &self.growth
    }

    /// 最後の `last` 回の実行のうち、それまでに見ていない状態を1つ以上見つけた実行の千分率(切り捨て)。
    /// 頭打ちの目安(0 に近いほど、実行を足しても新しい状態が出ない)。`last` は実行の数までに縮め、
    /// 実行がなければ 0。
    pub fn new_rate(&self, last: usize) -> i64 {
        let n = last.min(self.growth.len());
        if n == 0 {
            return 0;
        }
        let start = self.growth.len() - n;
        let found = (start..self.growth.len())
            .filter(|&i| {
                let before = if i == 0 { 0 } else { self.growth[i - 1] };
                self.growth[i] > before
            })
            .count();
        (found * 1000 / n) as i64
    }

    /// 表示に使う「最後の何回」(実行の1割。1〜20 回)。
    fn tail(&self) -> usize {
        (self.runs / 10).clamp(1, 20)
    }
}

impl fmt::Display for Reach {
    /// 到達した状態の数、1回あたりの分布、最後の実行(1割・最大20回)で新しい状態を見つけた実行の割合。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "到達した状態 {}({} 回の実行)",
            self.distinct(),
            self.runs
        )?;
        if let Some(stats) = self.per_run() {
            write!(f, " / 1回あたり {stats}")?;
            let tail = self.tail();
            let rate = self.new_rate(tail);
            write!(
                f,
                " / 最後の {tail} 回で新しい状態を見つけた実行 {}.{}%",
                rate / 10,
                rate % 10
            )?;
        }
        Ok(())
    }
}
