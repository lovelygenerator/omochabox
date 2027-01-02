//! Breadth of choice ([`Choices`]): how commands are used, how many were rejected, and how many options there were.

use omochabox::__tr as tr;
use std::collections::BTreeMap;
use std::fmt;

use omochabox::RuleSet;

use super::{FuzzRun, Stats, Tally};

/// How one command was used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Usage {
    /// How many times it was used
    pub uses: usize,
    /// How many of those were rejected (only counted with [`Fuzz::ignored`](super::Fuzz::ignored))
    pub ignored: usize,
    /// The number of runs that used it at least once
    pub runs: usize,
}

/// The breadth of choice in a bot's runs: how often each command was used and its share, the share of rejected
/// commands, the commands that were never used, and the distribution of the number of options when choosing a command
/// (min, median, max and mean, and how often there was only one).
///
/// It only counts facts and does not decide which values are good.
///
/// ```ignore
/// let runs = Fuzz::<Rules>::from_start(start(4))
///     .no_steps()
///     .policy(Builders)
///     .options(|g| choices_of(g).len())                       // the number of possible moves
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

/// The name for the number of options (for the internal tally).
const OPTIONS: &str = "options";

impl Choices {
    /// Counts a set of runs. Unused commands are looked up in `COMMANDS`, without the staging ones.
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

    /// The total number of commands used.
    pub fn total(&self) -> usize {
        self.usage.values().map(|u| u.uses).sum()
    }

    /// How each command was used, in order of name.
    pub fn usage(&self) -> &BTreeMap<&'static str, Usage> {
        &self.usage
    }

    /// The share of the command `name` in all uses, in thousandths (rounded down; 0 if it was never used).
    pub fn share(&self, name: &str) -> i64 {
        let uses = self.usage.get(name).map_or(0, |u| u.uses);
        permille(uses, self.total())
    }

    /// The commands that were never used, without the staging ones, in declaration order.
    pub fn unused(&self) -> &[&'static str] {
        &self.unused
    }

    /// The share of rejected commands, in thousandths (rounded down). `None` without
    /// [`Fuzz::ignored`](super::Fuzz::ignored).
    pub fn ignored_rate(&self) -> Option<i64> {
        let ignored: usize = self.usage.values().map(|u| u.ignored).sum();
        (self.judged > 0).then(|| permille(ignored, self.judged))
    }

    /// A summary of the number of options when choosing a command. `None` without
    /// [`Fuzz::options`](super::Fuzz::options).
    pub fn options(&self) -> Option<Stats> {
        self.options.stats(OPTIONS)
    }

    /// How often there was only one option, in thousandths (rounded down): moves without a real choice.
    pub fn forced_rate(&self) -> Option<i64> {
        let n = self.options()?.count;
        Some(permille(self.forced, n))
    }

    /// How often the number of options was 0: the bot chose a command outside the counted options, which hints that the
    /// counting may be off.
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
    /// The total on the first line, then each command (most used first), the unused commands and the number of options.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            tr!(
                "{} commands ({} runs)",
                "コマンド {} 回({} 回の実行)",
                self.total(),
                self.runs
            )
        )?;
        if let Some(r) = self.ignored_rate() {
            write!(f, "{}", tr!(" / rejected {}", " / 無効 {}", percent(r)))?;
        }
        let mut rows: Vec<(&&str, &Usage)> = self.usage.iter().collect();
        rows.sort_by(|a, b| b.1.uses.cmp(&a.1.uses).then(a.0.cmp(b.0)));
        for (name, u) in rows {
            write!(
                f,
                "{}",
                tr!(
                    "\n  {name}: {} times {} (used in {}/{} runs)",
                    "\n  {name}: {} 回 {}(使った実行 {}/{})",
                    u.uses,
                    percent(self.share(name)),
                    u.runs,
                    self.runs
                )
            )?;
            if self.judged > 0 && u.ignored > 0 {
                write!(f, "{}", tr!(", rejected {}", " 無効 {}", u.ignored))?;
            }
        }
        if !self.unused.is_empty() {
            write!(
                f,
                "{}",
                tr!(
                    "\nunused commands: {}",
                    "\n使われなかったコマンド: {}",
                    self.unused.join(", ")
                )
            )?;
        }
        if let (Some(stats), Some(forced)) = (self.options(), self.forced_rate()) {
            write!(
                f,
                "{}",
                tr!(
                    "\noptions per choice: {stats} / only one {}",
                    "\n有効手の数: {stats} / 1手だけ {}",
                    percent(forced)
                )
            )?;
            if self.stuck > 0 {
                write!(f, "{}", tr!(" / none {} times", " / 0手 {} 回", self.stuck))?;
            }
        }
        Ok(())
    }
}
