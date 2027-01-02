//! Counts whether every command, kind of event, label and result appeared ([`Coverage`]).

use omochabox::__tr as tr;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::{Debug, Write as _};
use std::marker::PhantomData;
use std::rc::Rc;

use omochabox::{RuleSet, Status};

use super::FuzzRun;
use crate::report::{StartFn, Starts};
use crate::runtime::{Runtime, ValueRuntime};
use crate::scenario::ScenarioError;
use crate::DebugText;

/// Counts whether every command and kind of event (and any label you want to count) appeared.
///
/// Add up the results of several `Fuzz` runs (random commands, bots and so on) and scripts, then check.
/// Staging commands (`staging`) are not checked.
/// Kinds of events are counted even without a label function, by the leading name of the `Debug` output
/// ([`event_kind`]).
///
/// ```ignore
/// let mut cover = Coverage::<Rules>::new().labeler(|e| ignored_reason(e)); // count the reasons of Ignored and so on
/// cover.add_runs(&random_runs).add_runs(&builder_runs);
/// cover.assert_all_commands();
/// cover.assert_events(&["Built", "Traded", "Finished"]);
/// cover.assert_labels(&["NoGold", "Occupied"]);
/// ```
pub struct Coverage<R: RuleSet> {
    commands: BTreeMap<&'static str, u64>,
    events: BTreeMap<String, u64>,
    labels: BTreeMap<String, u64>,
    results: BTreeMap<String, u64>,
    labeler: Option<Labeler<R>>,
    /// A function that makes a label from an event and the state right after it (`labeler_in`, used when running scripts)
    labeler_in: Option<LabelerIn<R>>,
    /// The starting positions (only when registered with `starts`)
    start: Option<(StartFn<R::State>, &'static [&'static str])>,
    _rules: PhantomData<fn() -> R>,
}

/// A function that makes a label from an event (`Coverage::labeler`).
type Labeler<R> = Box<LabelFn<R>>;
/// The type of a function that makes labels (when borrowed).
type LabelFn<R> = dyn Fn(&<R as RuleSet>::Event) -> Option<String>;
/// A function that makes a label from an event and the state right after it (`Coverage::labeler_in`).
type LabelerIn<R> = Box<LabelInFn<R>>;
/// The type of a label function that also looks at the state (when borrowed).
type LabelInFn<R> = dyn Fn(&<R as RuleSet>::Event, &<R as RuleSet>::State) -> Option<String>;

impl<R: RuleSet> Default for Coverage<R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<R: RuleSet> Coverage<R> {
    /// An empty count.
    pub fn new() -> Self {
        Self {
            commands: BTreeMap::new(),
            events: BTreeMap::new(),
            labels: BTreeMap::new(),
            results: BTreeMap::new(),
            labeler: None,
            labeler_in: None,
            start: None,
            _rules: PhantomData,
        }
    }

    /// Registers a function that makes a label from an event. It then counts events from every source: `add_runs`,
    /// `add_events` and `run_scenario`. Events for which it returns `None` are not counted.
    ///
    /// ```ignore
    /// let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
    ///     Event::Ignored { reason, .. } => Some(format!("{reason:?}")),   // Debug of derive(Arg) is the script name
    ///     _ => None,
    /// });
    /// ```
    pub fn labeler(mut self, label: impl Fn(&R::Event) -> Option<String> + 'static) -> Self {
        self.labeler = Some(Box::new(label));
        self
    }

    /// Registers a function that makes a label from an event and the state right after it. Use it for labels that the event
    /// alone does not decide, such as counting the reasons of `Ignored` per phase (the same idea as
    /// [`Narrate::event_in`](crate::Narrate::event_in)).
    ///
    /// Only `run_scenario` (scripts) uses it. For `Fuzz` runs, pass the same function to
    /// [`Fuzz::labeler_in`](super::Fuzz::labeler_in); the labels stay in [`FuzzRun::labels`] and `add_runs` counts them.
    /// `add_events` does not use it, because it has no state.
    ///
    /// ```ignore
    /// fn phase_label(e: &Event, g: &Glint) -> Option<String> {
    ///     match e {
    ///         Event::Ignored { reason } => Some(format!("{reason:?}@{:?}", g.phase)),
    ///         _ => None,
    ///     }
    /// }
    /// let runs = Fuzz::<Rules>::new().command(random).labeler_in(phase_label).run();
    /// let mut cover = Coverage::<Rules>::new().labeler_in(phase_label);
    /// cover.add_runs(&runs).run_scenario(source)?;
    /// ```
    pub fn labeler_in(
        mut self,
        label: impl Fn(&R::Event, &R::State) -> Option<String> + 'static,
    ) -> Self {
        self.labeler_in = Some(Box::new(label));
        self
    }

    /// Registers named starting positions (`Starts`), so that `run_scenario` starts from `#!from name` at the top of a
    /// script.
    pub fn starts<N>(mut self) -> Self
    where
        N: Starts<Rules = R>,
    {
        self.start = Some((N::start, N::STARTS));
        self
    }

    /// Counts the kinds of events, and their labels if a label function is registered (for events from hand-written tests
    /// and so on).
    pub fn add_events<'e, I>(&mut self, events: I) -> &mut Self
    where
        I: IntoIterator<Item = &'e R::Event>,
        R::Event: 'e + Debug,
    {
        for event in events {
            *self.events.entry(event_kind(event)).or_default() += 1;
            if let Some(label) = &self.labeler {
                if let Some(l) = label(event) {
                    *self.labels.entry(l).or_default() += 1;
                }
            }
        }
        self
    }

    /// Counts a result label (`Status::Finished::result`) once.
    pub fn add_result(&mut self, result: impl Into<String>) -> &mut Self {
        *self.results.entry(result.into()).or_default() += 1;
        self
    }

    /// Runs a script from the initial state (`Default`, or with `#!from` the position registered with `starts`) and counts
    /// its commands and events (with the label functions). If the rule set declares `#[rule(status)]`, the script can use
    /// `advance`, and if the game is over at the end, its result label is counted too.
    ///
    /// # Errors
    ///
    /// If the script cannot be read (a format error, an unknown command, a bad argument, an unregistered starting
    /// position and so on), or a bounded advance (`step until … max N`) exceeds its limit. Errors have a line number.
    pub fn run_scenario(&mut self, source: &str) -> Result<&mut Self, ScenarioError>
    where
        R::State: Default + Debug,
        R::Event: Debug,
    {
        let status: Option<fn(&R::State) -> Status> = R::HAS_STATUS.then_some(R::status);
        let counts = Rc::new(RefCell::new(TapCounts::default()));
        // 数えるランタイムは実行の間だけ Coverage のラベルの関数を借りる。数えた結果は Rc で受け取る
        let (start, names) = match self.start {
            Some((f, names)) => (Some(f), names),
            None => (None, &[][..]),
        };
        let state = crate::cli::initial_state(source, None, start, names)?;
        let tap = Tap::<R> {
            inner: ValueRuntime::from_state(state),
            labeler: self.labeler.as_deref(),
            labeler_in: self.labeler_in.as_deref(),
            status,
            counts: Rc::clone(&counts),
        };
        // 実行は台本のログと同じ処理(report)に任せ、ランタイムを包んで数える。ログの文字列は捨てる
        crate::report::run::<DebugText<R>, _>(source, tap, crate::report::Format::Text)?;
        let counts = counts.take();
        for name in counts.commands {
            *self.commands.entry(name).or_default() += 1;
        }
        for kind in counts.events {
            *self.events.entry(kind).or_default() += 1;
        }
        for l in counts.labels {
            *self.labels.entry(l).or_default() += 1;
        }
        if let Some(result) = counts.result {
            self.add_result(result);
        }
        Ok(self)
    }

    /// Counts one use of a command.
    fn add_command(&mut self, command: &R::Command) -> &mut Self {
        *self.commands.entry(R::command_name(command)).or_default() += 1;
        self
    }

    /// Counts the commands and events (kinds, and labels if a label function is registered) of one run.
    /// It also counts the labels left by `Fuzz::labeler_in` ([`FuzzRun::labels`]), and the result label if the game ended.
    fn add_run(&mut self, run: &FuzzRun<R>) -> &mut Self
    where
        R::Event: Debug,
    {
        for (_, command) in &run.commands {
            self.add_command(command);
        }
        self.add_events(&run.events);
        for l in &run.labels {
            *self.labels.entry(l.clone()).or_default() += 1;
        }
        if let Some(result) = run.result() {
            self.add_result(result.to_string());
        }
        self
    }

    /// Counts `Fuzz` runs together: their commands, kinds of events, labels if a label function is registered, and result
    /// labels if the games ended.
    pub fn add_runs(&mut self, runs: &[FuzzRun<R>]) -> &mut Self
    where
        R::Event: Debug,
    {
        for run in runs {
            self.add_run(run);
        }
        self
    }

    /// How many times a command was used.
    pub fn command_count(&self, name: &str) -> u64 {
        self.commands.get(name).copied().unwrap_or(0)
    }

    /// How many times a kind of event ([`event_kind`], the leading name of the `Debug` output) appeared.
    pub fn event_count(&self, kind: &str) -> u64 {
        self.events.get(kind).copied().unwrap_or(0)
    }

    /// Checks that each of the given kinds of events appeared at least once. Panics if any is missing.
    ///
    /// A kind is the name from [`event_kind`] (`"Moved"` for `Event::Moved { .. }`).
    /// Count what is inside a wrapped event (`Hit` in `Event::Battle(battle::Event::Hit { .. })`) with a label function.
    ///
    /// # Panics
    ///
    /// If a kind never appeared.
    pub fn assert_events(&self, expected: &[&str]) {
        let missing: Vec<&str> = expected
            .iter()
            .copied()
            .filter(|k| self.event_count(k) == 0)
            .collect();
        assert!(
            missing.is_empty(),
            "{}",
            tr!(
                "kinds of events that never appeared: {missing:?}\nkinds that appeared: {:?}",
                "一度も出なかったイベントの種類があります: {missing:?}\n出た種類: {:?}",
                self.events
            )
        );
    }

    /// How many times a label was counted.
    pub fn label_count(&self, label: &str) -> u64 {
        self.labels.get(label).copied().unwrap_or(0)
    }

    /// The commands that were never used (without the staging ones, in declaration order).
    pub(super) fn missing_commands(&self) -> Vec<&'static str> {
        R::COMMANDS
            .iter()
            .filter(|spec| !spec.staging && self.command_count(spec.name) == 0)
            .map(|spec| spec.name)
            .collect()
    }

    /// Checks that every command except the staging ones was used at least once. Panics if any is missing.
    ///
    /// # Panics
    ///
    /// If a command (except the staging ones) was never used.
    pub fn assert_all_commands(&self) {
        let missing = self.missing_commands();
        assert!(
            missing.is_empty(),
            "{}",
            tr!(
                "commands that were never used: {missing:?}\ncommands used: {:?}",
                "一度も使われなかったコマンドがあります: {missing:?}\n使ったコマンド: {:?}",
                self.commands
            )
        );
    }

    /// How many times a result label was counted.
    pub fn result_count(&self, result: &str) -> u64 {
        self.results.get(result).copied().unwrap_or(0)
    }

    /// Checks that every value of a list (such as `ALL` of an enum) was counted at least once as the label `label(value)`.
    /// You do not write the expected list by hand, so a newly added reason of `Ignored` is not missed. Panics if any is
    /// missing.
    ///
    /// ```ignore
    /// cover.assert_labels_each(Ignore::ALL, |r| format!("{r:?}"));
    /// ```
    ///
    /// # Panics
    ///
    /// If a label was never counted.
    pub fn assert_labels_each<T>(
        &self,
        values: impl IntoIterator<Item = T>,
        label: impl Fn(&T) -> String,
    ) {
        let expected: Vec<String> = values.into_iter().map(|v| label(&v)).collect();
        let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
        self.assert_labels(&expected);
    }

    /// Checks that each of the given result labels was counted at least once. Panics if any is missing.
    ///
    /// # Panics
    ///
    /// If a result never appeared.
    pub fn assert_results(&self, expected: &[&str]) {
        let missing: Vec<&str> = expected
            .iter()
            .copied()
            .filter(|r| self.result_count(r) == 0)
            .collect();
        assert!(
            missing.is_empty(),
            "{}",
            tr!(
                "results that never appeared: {missing:?}\nresults that appeared: {:?}",
                "一度も出なかった決着の結果があります: {missing:?}\n出た結果: {:?}",
                self.results
            )
        );
    }

    /// Checks that each of the given labels was counted at least once. Panics if any is missing.
    ///
    /// # Panics
    ///
    /// If a label was never counted.
    pub fn assert_labels(&self, expected: &[&str]) {
        let missing: Vec<&str> = expected
            .iter()
            .copied()
            .filter(|l| self.label_count(l) == 0)
            .collect();
        assert!(
            missing.is_empty(),
            "{}",
            tr!(
                "labels that never appeared: {missing:?}\nlabels that appeared: {:?}",
                "一度も出なかったラベルがあります: {missing:?}\n出たラベル: {:?}",
                self.labels
            )
        );
    }
}

/// What `Coverage::run_scenario` counted.
#[derive(Default)]
struct TapCounts {
    commands: Vec<&'static str>,
    events: Vec<String>,
    labels: Vec<String>,
    result: Option<String>,
}

/// A runtime that only counts, used by `Coverage::run_scenario` to run scripts (a `ValueRuntime` inside).
struct Tap<'a, R: RuleSet> {
    inner: ValueRuntime<R>,
    labeler: Option<&'a LabelFn<R>>,
    labeler_in: Option<&'a LabelInFn<R>>,
    status: Option<fn(&R::State) -> Status>,
    counts: Rc<RefCell<TapCounts>>,
}

impl<R: RuleSet> Tap<'_, R>
where
    R::Event: Debug,
{
    fn count(&self, events: &[R::Event]) {
        let mut counts = self.counts.borrow_mut();
        counts.events.extend(events.iter().map(event_kind));
        if let Some(label) = self.labeler {
            counts.labels.extend(events.iter().filter_map(label));
        }
        if let Some(label) = self.labeler_in {
            let state = self.inner.state();
            counts
                .labels
                .extend(events.iter().filter_map(|e| label(e, state)));
        }
        if let Some(status) = self.status {
            counts.result = status(self.inner.state()).result().map(str::to_string);
        }
    }
}

impl<R: RuleSet> Runtime<R> for Tap<'_, R>
where
    R::Event: Debug,
{
    fn command(&mut self, command: R::Command) -> Vec<R::Event> {
        self.counts
            .borrow_mut()
            .commands
            .push(R::command_name(&command));
        let events = self.inner.command(command);
        self.count(&events);
        events
    }

    fn step(&mut self) -> Vec<R::Event> {
        let events = self.inner.step();
        self.count(&events);
        events
    }

    fn tick(&self) -> u64 {
        self.inner.tick()
    }

    fn state(&self) -> &R::State {
        self.inner.state()
    }
}

/// The name of a kind of event: the leading name of its `Debug` output (`Moved` for `Moved { to: .. }`, `Battle` for
/// `Battle(..)`). [`Coverage`] uses it to count kinds of events.
pub fn event_kind<E: Debug>(event: &E) -> String {
    let mut name = LeadingName(String::new());
    // 名前が終わったところで書き込みを打ち切る(大きなイベントの残りは整形しない)
    let _ = write!(name, "{event:?}");
    name.0
}

/// A writer that only accepts the leading name (alphanumerics and `_`) and stops with `Err` at any other character.
struct LeadingName(String);

impl std::fmt::Write for LeadingName {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        match s.find(|c: char| !(c.is_alphanumeric() || c == '_')) {
            None => {
                self.0.push_str(s);
                Ok(())
            }
            Some(end) => {
                self.0.push_str(&s[..end]);
                Err(std::fmt::Error)
            }
        }
    }
}
