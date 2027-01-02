//! Tallies of a bot's runs ([`Tally`]).

use omochabox::__tr as tr;
use std::collections::BTreeMap;
use std::fmt;

use omochabox::{AttrValue, RuleSet, Status};

use super::FuzzRun;

/// The category for runs that did not end.
pub const UNFINISHED: &str = "unfinished";

/// A tally of a bot's runs: the count per category, and the distribution of integers per name (min, median, max, mean).
///
/// It covers what measurement tests (`measure.rs`) would otherwise write by hand, such as counting result labels and the
/// min, median and max of scores. It does not judge good or bad. Print it with `Display` (`println!("{tally}")`).
///
/// ```ignore
/// let runs = Fuzz::<Rules>::new().seeds(0..100).policy(Builder::new()).stop_on_finished().run();
/// // Count by result label ("unfinished" if the game did not end) and collect the integer attributes (score and so on)
/// let tally = Tally::of(&runs);
/// println!("{tally}");
/// assert!(tally.count("clear") > 0);
/// // Change the categories: split clear by the number of stars
/// let tally = Tally::of_by(&runs, |r| Tally::label_with(r, "stars"));
/// // To measure without Fuzz (with your own bot loop), add the Status of each final state
/// let mut tally = Tally::new();
/// for state in &finals {
///     tally.record(&Rules::status(state), Some("continue"));
/// }
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    counts: BTreeMap<String, usize>,
    values: BTreeMap<String, Vec<i64>>,
}

/// A summary of a distribution of integers ([`Tally::stats`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stats {
    /// The number of values
    pub count: usize,
    /// The smallest
    pub min: i64,
    /// The median (the `count / 2`-th in ascending order, from 0)
    pub median: i64,
    /// The largest
    pub max: i64,
    /// The mean (rounded toward zero; displayed with 2 decimals)
    pub mean: i64,
    /// The sum
    pub sum: i128,
}

impl Tally {
    /// An empty tally.
    pub fn new() -> Self {
        Self::default()
    }

    /// Counts runs by result label ([`Tally::label`]) and collects the integer attributes of their endings by name.
    pub fn of<R: RuleSet>(runs: &[FuzzRun<R>]) -> Self {
        Self::of_by(runs, Self::label)
    }

    /// [`Tally::of`] with the category decided by `key`. Integer attributes are collected the same way.
    pub fn of_by<R: RuleSet>(runs: &[FuzzRun<R>], key: impl Fn(&FuzzRun<R>) -> String) -> Self {
        let mut tally = Self::new();
        for run in runs {
            tally.count(key(run));
            if let Some(status) = &run.status {
                for (name, value) in status.attributes() {
                    if let AttrValue::Int(v) = value {
                        tally.value(name.as_str(), *v);
                    }
                }
            }
        }
        tally
    }

    /// The result label of a run, or [`UNFINISHED`] if it did not end.
    pub fn label<R: RuleSet>(run: &FuzzRun<R>) -> String {
        status_label(run.status.as_ref(), None)
    }

    /// A category made of the result label and the value of the attribute `name` (`clear stars=2`). Only the label if there is no
    /// such attribute.
    pub fn label_with<R: RuleSet>(run: &FuzzRun<R>, name: &str) -> String {
        status_label(run.status.as_ref(), Some(name))
    }

    /// Adds the progress of one game (for measuring without `Fuzz`). If it is finished, it counts the result label (with the
    /// value of the attribute `by`, if given, in the form of [`Tally::label_with`]) and collects the integer attributes.
    /// Otherwise it counts [`UNFINISHED`].
    pub fn record(&mut self, status: &Status, by: Option<&str>) -> &mut Self {
        self.count(status_label(Some(status), by));
        for (name, value) in status.attributes() {
            if let AttrValue::Int(v) = value {
                self.value(name.as_str(), *v);
            }
        }
        self
    }

    /// Adds another tally to this one (to combine the results of parallel measurements).
    pub fn merge(&mut self, other: Tally) -> &mut Self {
        for (k, n) in other.counts {
            *self.counts.entry(k).or_default() += n;
        }
        for (k, v) in other.values {
            self.values.entry(k).or_default().extend(v);
        }
        self
    }

    /// Counts the category `key` once.
    pub fn count(&mut self, key: impl Into<String>) -> &mut Self {
        *self.counts.entry(key.into()).or_default() += 1;
        self
    }

    /// Adds one integer value under `name` (to collect values that are not attributes, such as the number of turns or the floor
    /// reached).
    pub fn value(&mut self, name: impl Into<String>, value: i64) -> &mut Self {
        self.values.entry(name.into()).or_default().push(value);
        self
    }

    /// The count per category, in order of category name.
    pub fn counts(&self) -> &BTreeMap<String, usize> {
        &self.counts
    }

    /// The count of the category `key` (0 if there is none).
    pub fn get(&self, key: &str) -> usize {
        self.counts.get(key).copied().unwrap_or(0)
    }

    /// The total count.
    pub fn total(&self) -> usize {
        self.counts.values().sum()
    }

    /// A summary of the values under `name` (`None` if there are none).
    pub fn stats(&self, name: &str) -> Option<Stats> {
        let values = self.values.get(name)?;
        if values.is_empty() {
            return None;
        }
        let mut sorted = values.clone();
        sorted.sort_unstable();
        let count = sorted.len();
        let sum: i128 = sorted.iter().map(|v| i128::from(*v)).sum();
        Some(Stats {
            count,
            min: sorted[0],
            median: sorted[count / 2],
            max: sorted[count - 1],
            mean: (sum.div_euclid(count as i128)) as i64,
            sum,
        })
    }

    /// The values under `name`, in the order added (empty if there are none), to look into the distribution yourself.
    pub fn values(&self, name: &str) -> &[i64] {
        self.values.get(name).map_or(&[], Vec::as_slice)
    }

    /// How many times each value under `name` occurred, in ascending order (empty if there are none). It saves you from putting
    /// the values into category names for `count`.
    ///
    /// ```
    /// use omochabox_runtime::testing::Tally;
    ///
    /// let mut tally = Tally::new();
    /// for turns in [3, 5, 3, 4] {
    ///     tally.value("turns", turns);
    /// }
    /// let hist: Vec<(i64, usize)> = tally.histogram("turns").into_iter().collect();
    /// assert_eq!(hist, [(3, 2), (4, 1), (5, 1)]);
    /// ```
    pub fn histogram(&self, name: &str) -> BTreeMap<i64, usize> {
        let mut out = BTreeMap::new();
        for v in self.values(name) {
            *out.entry(*v).or_default() += 1;
        }
        out
    }

    /// The names with collected values, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }
}

/// The result label if the game ended (with ` by=value` if it has the attribute `by`), otherwise [`UNFINISHED`].
fn status_label(status: Option<&Status>, by: Option<&str>) -> String {
    let Some(status @ Status::Finished { result, .. }) = status else {
        return UNFINISHED.to_string();
    };
    match by.and_then(|name| status.attribute(name).map(|v| (name, v))) {
        Some((name, v)) => format!("{result} {name}={v}"),
        None => result.to_string(),
    }
}

impl Stats {
    /// 100 times the mean (rounded toward zero, for displaying 2 decimals)
    fn mean_x100(&self) -> i128 {
        self.sum * 100 / self.count as i128
    }
}

impl fmt::Display for Stats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = self.mean_x100();
        let sign = if m < 0 { "-" } else { "" };
        let m = m.abs();
        write!(
            f,
            "{}",
            tr!(
                "min {} / median {} / max {} / mean {sign}{}.{:02} ({} values)",
                "最小 {} / 中央 {} / 最大 {} / 平均 {sign}{}.{:02}({} 件)",
                self.min,
                self.median,
                self.max,
                m / 100,
                m % 100,
                self.count
            )
        )
    }
}

impl fmt::Display for Tally {
    /// The count per category on the first line (left out if nothing was counted), then a summary of the values per name, one
    /// per line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut lines = Vec::new();
        if !self.counts.is_empty() {
            let counts: Vec<String> = self
                .counts
                .iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect();
            lines.push(tr!(
                "{} (total {})",
                "{}(計 {})",
                counts.join(" / "),
                self.total()
            ));
        }
        let indent = if lines.is_empty() { "" } else { "  " };
        for name in self.names() {
            if let Some(stats) = self.stats(name) {
                lines.push(format!("{indent}{name}: {stats}"));
            }
        }
        f.write_str(&lines.join("\n"))
    }
}
