//! Reached states ([`Reach`]): how many distinct states a bot's runs reached, and how that grows with each run.

use omochabox::__tr as tr;
use std::collections::BTreeSet;
use std::fmt;

use omochabox::RuleSet;

use super::{FuzzRun, Stats, Tally};

/// The name for the number of states reached in one run (for the internal tally).
const STATES: &str = "states";

/// How widely a bot's runs spread over the states: the number of distinct states over all runs, the distribution per run,
/// and the running total as runs are added (has it leveled off?). It counts runs recorded with
/// [`Fuzz::reach`](super::Fuzz::reach).
///
/// Two states are the same if the hashes of their labels from `reach` are (FNV-1a, 64 bits). Collisions are not accounted
/// for (even with 100 million distinct states the chance of one is about 1 in 3,000).
/// It only counts facts and does not decide which values are good. To find the reachable states of small rules
/// exhaustively, use [`Diagram::state_count`](crate::diagram::Diagram::state_count).
///
/// ```ignore
/// let runs = Fuzz::<Rules>::from_start(start(2))
///     .seeds(1..=200)
///     .policy(Builders)
///     .reach(|g: &Game| format!("{:?}", view(g, None)))
///     .stop_on_finished()
///     .run();
/// let reach = Reach::of(&runs);
/// println!("{reach}");               // reached … states / per run … / of the last 20 runs, … found new states
/// assert!(reach.distinct() > 1_000);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
    runs: usize,
    growth: Vec<usize>,
    per_run: Tally,
}

impl Reach {
    /// Counts a set of runs. It adds them in order (the order of the seeds) and records the running total.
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

    /// The number of runs counted.
    pub fn runs(&self) -> usize {
        self.runs
    }

    /// The number of distinct states reached over all runs.
    pub fn distinct(&self) -> usize {
        self.growth.last().copied().unwrap_or(0)
    }

    /// A summary of the number of distinct states reached in one run. `None` if there are no runs.
    pub fn per_run(&self) -> Option<Stats> {
        self.per_run.stats(STATES)
    }

    /// The running total of distinct states after each run, in order. When it grows more slowly, the bot has seen almost
    /// everything within its reach.
    pub fn growth(&self) -> &[usize] {
        &self.growth
    }

    /// Of the last `last` runs, the share that found at least one state not seen before, in thousandths (rounded down).
    /// It hints at leveling off: the closer to 0, the fewer new states more runs would bring. `last` is capped at the number
    /// of runs, and the result is 0 if there are none.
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

    /// How many last runs the display uses (a tenth of the runs, from 1 to 20).
    fn tail(&self) -> usize {
        (self.runs / 10).clamp(1, 20)
    }
}

impl fmt::Display for Reach {
    /// The number of reached states, the distribution per run, and the share of the last runs (a tenth, at most 20) that found
    /// new states.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            tr!(
                "reached {} states ({} runs)",
                "到達した状態 {}({} 回の実行)",
                self.distinct(),
                self.runs
            )
        )?;
        if let Some(stats) = self.per_run() {
            write!(f, "{}", tr!(" / per run: {stats}", " / 1回あたり {stats}"))?;
            let tail = self.tail();
            let rate = self.new_rate(tail);
            write!(
                f,
                "{}",
                tr!(
                    " / of the last {tail} runs, {}.{}% found new states",
                    " / 最後の {tail} 回で新しい状態を見つけた実行 {}.{}%",
                    rate / 10,
                    rate % 10
                )
            )?;
        }
        Ok(())
    }
}
