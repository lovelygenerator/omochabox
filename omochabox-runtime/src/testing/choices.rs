//! 選択の幅([`Choices`]): コマンドの使われ方・無効操作の割合・有効手の数の分布。

use std::collections::BTreeMap;
use std::fmt;

use omochabox::RuleSet;

use super::{FuzzRun, Stats, Tally};

/// 1つのコマンドの使われ方。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Usage {
    /// 使われた回数
    pub uses: usize,
    /// そのうち無効だった回数([`Fuzz::ignored`](super::Fuzz::ignored) を指定したときだけ数える)
    pub ignored: usize,
    /// 1回以上使った実行の数
    pub runs: usize,
}

/// 遊び手の実行の選択の幅: コマンドごとの使用回数と割合、無効操作の割合、使われなかったコマンド、
/// コマンドを選ぶ局面の有効手の数の分布(最小・中央・最大・平均と、1手しかなかった割合)。
///
/// 数えるのは事実だけで、どの値を良しとするかは決めない。
///
/// ```ignore
/// let runs = Fuzz::<Rules>::from_start(start(4))
///     .no_steps()
///     .policy(Builders)
///     .options(|g| choices_of(g).len())                       // 選べる操作の数
///     .ignored(|ev| ev.iter().any(|e| matches!(e, Event::Ignored { .. })))
///     .stop_on_finished()
///     .run();
/// println!("{}", Choices::of(&runs));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices {
    usage: BTreeMap<&'static str, Usage>,
    unused: Vec<&'static str>,
    runs: usize,
    judged: usize,
    options: Tally,
    forced: usize,
    stuck: usize,
}

/// 有効手の数の値の名前(内部の集計用)。
const OPTIONS: &str = "options";

impl Choices {
    /// 実行の集まりから数える。使われなかったコマンドは仕込みを除く `COMMANDS` から探す。
    pub fn of<R: RuleSet>(runs: &[FuzzRun<R>]) -> Self {
        let mut usage: BTreeMap<&'static str, Usage> = BTreeMap::new();
        let mut judged = 0;
        let mut options = Tally::new();
        let (mut forced, mut stuck) = (0, 0);
        for run in runs {
            let mut used_here = Vec::new();
            for (i, (_, command)) in run.commands.iter().enumerate() {
                let name = R::command_name(command);
                let u = usage.entry(name).or_default();
                u.uses += 1;
                if let Some(&bad) = run.ignored.get(i) {
                    judged += 1;
                    if bad {
                        u.ignored += 1;
                    }
                }
                if !used_here.contains(&name) {
                    used_here.push(name);
                    u.runs += 1;
                }
            }
            for &n in &run.options {
                options.value(OPTIONS, n as i64);
                match n {
                    0 => stuck += 1,
                    1 => forced += 1,
                    _ => {}
                }
            }
        }
        let unused = R::COMMANDS
            .iter()
            .filter(|spec| !spec.staging && !usage.contains_key(spec.name))
            .map(|spec| spec.name)
            .collect();
        Choices {
            usage,
            unused,
            runs: runs.len(),
            judged,
            options,
            forced,
            stuck,
        }
    }

    /// コマンドの使用回数の合計。
    pub fn total(&self) -> usize {
        self.usage.values().map(|u| u.uses).sum()
    }

    /// コマンドごとの使われ方(名前の順)。
    pub fn usage(&self) -> &BTreeMap<&'static str, Usage> {
        &self.usage
    }

    /// コマンド `name` の使用回数の、全体に対する千分率(切り捨て。使われなければ 0)。
    pub fn share(&self, name: &str) -> i64 {
        let uses = self.usage.get(name).map_or(0, |u| u.uses);
        permille(uses, self.total())
    }

    /// 仕込みを除き、一度も使われなかったコマンド(宣言順)。
    pub fn unused(&self) -> &[&'static str] {
        &self.unused
    }

    /// 無効だったコマンドの千分率(切り捨て)。[`Fuzz::ignored`](super::Fuzz::ignored) を指定していなければ `None`。
    pub fn ignored_rate(&self) -> Option<i64> {
        let ignored: usize = self.usage.values().map(|u| u.ignored).sum();
        (self.judged > 0).then(|| permille(ignored, self.judged))
    }

    /// コマンドを選ぶ局面の有効手の数の要約。[`Fuzz::options`](super::Fuzz::options) を指定していなければ `None`。
    pub fn options(&self) -> Option<Stats> {
        self.options.stats(OPTIONS)
    }

    /// 有効手が1つしかなかった局面の千分率(切り捨て。選ぶ余地のない手)。
    pub fn forced_rate(&self) -> Option<i64> {
        let n = self.options()?.count;
        Some(permille(self.forced, n))
    }

    /// 有効手が0と数えた局面の数(遊び手が有効手の外のコマンドを選んだ。数え方が合っているかの目安)。
    pub fn stuck(&self) -> usize {
        self.stuck
    }
}

fn permille(n: usize, total: usize) -> i64 {
    (n * 1000).checked_div(total).map_or(0, |p| p as i64)
}

fn percent(p: i64) -> String {
    format!("{}.{}%", p / 10, p % 10)
}

impl fmt::Display for Choices {
    /// 1行目に全体、続けてコマンドごと(多い順)、使われなかったコマンド、有効手の数。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "コマンド {} 回({} 回の実行)", self.total(), self.runs)?;
        if let Some(r) = self.ignored_rate() {
            write!(f, " / 無効 {}", percent(r))?;
        }
        let mut rows: Vec<(&&str, &Usage)> = self.usage.iter().collect();
        rows.sort_by(|a, b| b.1.uses.cmp(&a.1.uses).then(a.0.cmp(b.0)));
        for (name, u) in rows {
            write!(
                f,
                "\n  {name}: {} 回 {}(使った実行 {}/{})",
                u.uses,
                percent(self.share(name)),
                u.runs,
                self.runs
            )?;
            if self.judged > 0 && u.ignored > 0 {
                write!(f, " 無効 {}", u.ignored)?;
            }
        }
        if !self.unused.is_empty() {
            write!(f, "\n使われなかったコマンド: {}", self.unused.join(", "))?;
        }
        if let (Some(stats), Some(forced)) = (self.options(), self.forced_rate()) {
            write!(f, "\n有効手の数: {stats} / 1手だけ {}", percent(forced))?;
            if self.stuck > 0 {
                write!(f, " / 0手 {} 回", self.stuck)?;
            }
        }
        Ok(())
    }
}
