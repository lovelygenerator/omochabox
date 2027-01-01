//! 遊び手の実行の集計([`Tally`])。

use std::collections::BTreeMap;
use std::fmt;

use omochabox::{AttrValue, RuleSet, Status};

use super::FuzzRun;

/// 決着しなかった実行の分類名。
pub const UNFINISHED: &str = "unfinished";

/// 遊び手の実行の集計: 分類ごとの回数と、名前ごとの整数の分布(最小・中央・最大・平均)。
///
/// 計測のテスト(`measure.rs`)が手で書いていた「結果のラベルを数える」「得点の最小・中央・最大」を
/// まとめたもの。判断(良し悪し)はしない。表示は `Display`(`println!("{tally}")`)。
///
/// ```ignore
/// let runs = Fuzz::<Rules>::new().seeds(0..100).policy(Builder::new()).stop_on_finished().run();
/// // 結果のラベル(未決着は "unfinished")で数え、決着の整数の属性(score など)を集める
/// let tally = Tally::of(&runs);
/// println!("{tally}");
/// assert!(tally.count("clear") > 0);
/// // 分類を変える: clear だけ星の数で分ける
/// let tally = Tally::of_by(&runs, |r| Tally::label_with(r, "stars"));
/// // Fuzz を使わない計測(自前の遊び手のループ)は、最後の状態の Status を1つずつ足す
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

/// 整数の分布の要約([`Tally::stats`])。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stats {
    /// 値の数
    pub count: usize,
    /// 最小
    pub min: i64,
    /// 中央(小さい順に並べた `count / 2` 番目。0始まり)
    pub median: i64,
    /// 最大
    pub max: i64,
    /// 平均(切り捨て。表示は小数2桁)
    pub mean: i64,
    /// 合計
    pub sum: i128,
}

impl Tally {
    /// 空の集計。
    pub fn new() -> Self {
        Self::default()
    }

    /// 実行を、結果のラベル([`Tally::label`])で数え、決着の整数の属性を名前ごとに集める。
    pub fn of<R: RuleSet>(runs: &[FuzzRun<R>]) -> Self {
        Self::of_by(runs, Self::label)
    }

    /// [`Tally::of`] の分類を `key` で決めるもの。整数の属性は同じく集める。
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

    /// 実行の結果のラベル。決着していなければ [`UNFINISHED`]。
    pub fn label<R: RuleSet>(run: &FuzzRun<R>) -> String {
        status_label(run.status.as_ref(), None)
    }

    /// 結果のラベルに、決着の属性 `name` の値を添えた分類(`clear stars=2`)。属性がなければラベルだけ。
    pub fn label_with<R: RuleSet>(run: &FuzzRun<R>, name: &str) -> String {
        status_label(run.status.as_ref(), Some(name))
    }

    /// 進行の状態を1つ足す(`Fuzz` を使わない計測用)。決着なら結果のラベル(`by` を渡せば
    /// その属性の値を添える。[`Tally::label_with`] と同じ形)で数え、整数の属性を集める。
    /// 決着していなければ [`UNFINISHED`] で数える。
    pub fn record(&mut self, status: &Status, by: Option<&str>) -> &mut Self {
        self.count(status_label(Some(status), by));
        for (name, value) in status.attributes() {
            if let AttrValue::Int(v) = value {
                self.value(name.as_str(), *v);
            }
        }
        self
    }

    /// ほかの集計を足し合わせる(並列に計測した結果をまとめるとき)。
    pub fn merge(&mut self, other: Tally) -> &mut Self {
        for (k, n) in other.counts {
            *self.counts.entry(k).or_default() += n;
        }
        for (k, v) in other.values {
            self.values.entry(k).or_default().extend(v);
        }
        self
    }

    /// 分類 `key` を1回数える。
    pub fn count(&mut self, key: impl Into<String>) -> &mut Self {
        *self.counts.entry(key.into()).or_default() += 1;
        self
    }

    /// 名前 `name` の整数の値を1つ足す(ターン数・到達階など、属性でない値を集めるとき)。
    pub fn value(&mut self, name: impl Into<String>, value: i64) -> &mut Self {
        self.values.entry(name.into()).or_default().push(value);
        self
    }

    /// 分類ごとの回数(分類の名前の順)。
    pub fn counts(&self) -> &BTreeMap<String, usize> {
        &self.counts
    }

    /// 分類 `key` の回数(なければ 0)。
    pub fn get(&self, key: &str) -> usize {
        self.counts.get(key).copied().unwrap_or(0)
    }

    /// 数えた回数の合計。
    pub fn total(&self) -> usize {
        self.counts.values().sum()
    }

    /// 名前 `name` の値の要約(値がなければ `None`)。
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

    /// 名前 `name` の値(足した順。なければ空)。分布を自分で調べるとき。
    pub fn values(&self, name: &str) -> &[i64] {
        self.values.get(name).map_or(&[], Vec::as_slice)
    }

    /// 名前 `name` の値ごとの回数(値の小さい順。なければ空)。分布を `count` に分類名を足して数えなくてよい。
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

    /// 値を集めた名前の一覧(名前の順)。
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }
}

/// 決着していれば結果のラベル(`by` の属性があれば ` by=値` を添える)、していなければ [`UNFINISHED`]。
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
    /// 平均の 100 倍(0 の側へ切り捨て。小数2桁の表示用)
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
            "最小 {} / 中央 {} / 最大 {} / 平均 {sign}{}.{:02}({} 件)",
            self.min,
            self.median,
            self.max,
            m / 100,
            m % 100,
            self.count
        )
    }
}

impl fmt::Display for Tally {
    /// 1行目に分類ごとの回数(数えていなければ出さない)、続けて名前ごとの値の要約を1行ずつ。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut lines = Vec::new();
        if !self.counts.is_empty() {
            let counts: Vec<String> = self
                .counts
                .iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect();
            lines.push(format!("{}(計 {})", counts.join(" / "), self.total()));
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
