//! 全コマンド・イベントの種類・ラベル・決着の結果が出たかの集計([`Coverage`])。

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

/// 全コマンド・イベントの種類(と、利用者が数えたいラベル)が出たかの集計。
///
/// 複数の `Fuzz`(ランダムな操作と遊び手など)の実行結果や台本を足し合わせてから確かめる。
/// 仕込みのコマンド(`staging`)は確かめる対象に入れない。
/// イベントの種類はラベルの関数がなくても数える(`Debug` 表記の先頭の名前。[`event_kind`])。
///
/// ```ignore
/// let mut cover = Coverage::<Rules>::new().labeler(|e| ignored_reason(e)); // Ignored の理由などを数える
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
    /// イベントと起きた直後の状態からラベルを作る関数(`labeler_in`。台本の実行で使う)
    labeler_in: Option<LabelerIn<R>>,
    /// 開始局面(`starts` で登録したときだけ)
    start: Option<(StartFn<R::State>, &'static [&'static str])>,
    _rules: PhantomData<fn() -> R>,
}

/// イベントからラベルを作る関数(`Coverage::labeler`)。
type Labeler<R> = Box<LabelFn<R>>;
/// ラベルを作る関数の型(借りて使うとき)。
type LabelFn<R> = dyn Fn(&<R as RuleSet>::Event) -> Option<String>;
/// イベントと起きた直後の状態からラベルを作る関数(`Coverage::labeler_in`)。
type LabelerIn<R> = Box<LabelInFn<R>>;
/// 状態も見るラベルの関数の型(借りて使うとき)。
type LabelInFn<R> = dyn Fn(&<R as RuleSet>::Event, &<R as RuleSet>::State) -> Option<String>;

impl<R: RuleSet> Default for Coverage<R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<R: RuleSet> Coverage<R> {
    /// 空の集計。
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

    /// イベントからラベルを作る関数を登録する。登録すると、`add_runs` /
    /// `add_events` / `run_scenario` のどの入口から入ったイベントも、この関数で数える。
    /// `None` を返したイベントは数えない。
    ///
    /// ```ignore
    /// let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
    ///     Event::Ignored { reason, .. } => Some(format!("{reason:?}")),   // derive(Arg) の Debug は台本の名前
    ///     _ => None,
    /// });
    /// ```
    pub fn labeler(mut self, label: impl Fn(&R::Event) -> Option<String> + 'static) -> Self {
        self.labeler = Some(Box::new(label));
        self
    }

    /// イベントと、それが起きた直後の状態からラベルを作る関数を登録する。
    /// `Ignored` の理由を局面ごとに数えるなど、イベントだけでは決まらないラベルに使う
    /// ([`Narrate::event_in`](crate::Narrate::event_in) と同じ考え方)。
    ///
    /// 使うのは `run_scenario`(台本)だけ。`Fuzz` の実行では同じ関数を [`Fuzz::labeler_in`](super::Fuzz::labeler_in) に
    /// 渡すと、その実行の [`FuzzRun::labels`] に残り、`add_runs` で数える。`add_events` は状態を持たないので使わない。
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

    /// 名前つきの開始局面(`Starts`)を登録する。`run_scenario` で、台本の先頭の `#!from 名前` の局面から始める。
    pub fn starts<N>(mut self) -> Self
    where
        N: Starts<Rules = R>,
    {
        self.start = Some((N::start, N::STARTS));
        self
    }

    /// イベントの種類と、登録したラベルの関数でラベルを数える(手書きのテストで起こしたイベントなど)。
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

    /// 決着の結果のラベル(`Status::Finished::result`)を1回数える。
    pub fn add_result(&mut self, result: impl Into<String>) -> &mut Self {
        *self.results.entry(result.into()).or_default() += 1;
        self
    }

    /// 台本を初期状態(`Default`。`#!from` があれば `starts` で登録した開始局面)から実行して、
    /// コマンドと(ラベルの関数で)イベントを数える。
    /// ルール集合が `#[rule(status)]` を宣言していれば、台本の `advance` が使え、最後に決着していれば
    /// 結果のラベルも数える。
    ///
    /// # Errors
    ///
    /// 台本を読めない(書式の誤り・知らないコマンド・引数の誤り・登録にない開始局面など)か、
    /// 上限つきの進め(`step until … max N`)が上限を超えたとき。エラーは行番号つき。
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

    /// コマンドを1回使ったと数える。
    fn add_command(&mut self, command: &R::Command) -> &mut Self {
        *self.commands.entry(R::command_name(command)).or_default() += 1;
        self
    }

    /// 1回の実行で与えたコマンドとイベント(種類と、ラベルの関数を登録していればラベル)を数える。
    /// 実行が `Fuzz::labeler_in` で残したラベル([`FuzzRun::labels`])も数える。決着していれば結果のラベルも数える。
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

    /// `Fuzz` の実行結果をまとめて数える: 与えたコマンド、イベントの種類、ラベルの関数を登録していればラベル、
    /// 決着していれば結果のラベル。
    pub fn add_runs(&mut self, runs: &[FuzzRun<R>]) -> &mut Self
    where
        R::Event: Debug,
    {
        for run in runs {
            self.add_run(run);
        }
        self
    }

    /// コマンドを使った回数。
    pub fn command_count(&self, name: &str) -> u64 {
        self.commands.get(name).copied().unwrap_or(0)
    }

    /// イベントの種類([`event_kind`]。`Debug` 表記の先頭の名前)が出た回数。
    pub fn event_count(&self, kind: &str) -> u64 {
        self.events.get(kind).copied().unwrap_or(0)
    }

    /// 与えたイベントの種類がどれも1回以上出たこと。足りなければ panic する。
    ///
    /// 種類は [`event_kind`] の名前(`Event::Moved { .. }` なら `"Moved"`)。
    /// 包んだイベントの中身(`Event::Battle(battle::Event::Hit { .. })` の `Hit`)はラベルの関数で数える。
    ///
    /// # Panics
    ///
    /// 一度も出なかった種類があるとき。
    pub fn assert_events(&self, expected: &[&str]) {
        let missing: Vec<&str> = expected
            .iter()
            .copied()
            .filter(|k| self.event_count(k) == 0)
            .collect();
        assert!(
            missing.is_empty(),
            "一度も出なかったイベントの種類があります: {missing:?}\n出た種類: {:?}",
            self.events
        );
    }

    /// ラベルを数えた回数。
    pub fn label_count(&self, label: &str) -> u64 {
        self.labels.get(label).copied().unwrap_or(0)
    }

    /// 一度も使われなかったコマンド(仕込みを除く。宣言順)。
    pub(super) fn missing_commands(&self) -> Vec<&'static str> {
        R::COMMANDS
            .iter()
            .filter(|spec| !spec.staging && self.command_count(spec.name) == 0)
            .map(|spec| spec.name)
            .collect()
    }

    /// 仕込みを除く全コマンドが1回以上使われたこと。足りなければ panic する。
    ///
    /// # Panics
    ///
    /// 一度も使われなかったコマンド(仕込みを除く)があるとき。
    pub fn assert_all_commands(&self) {
        let missing = self.missing_commands();
        assert!(
            missing.is_empty(),
            "一度も使われなかったコマンドがあります: {missing:?}\n使ったコマンド: {:?}",
            self.commands
        );
    }

    /// 決着の結果のラベルを数えた回数。
    pub fn result_count(&self, result: &str) -> u64 {
        self.results.get(result).copied().unwrap_or(0)
    }

    /// 値の並び(列挙の `ALL` など)のどれもが、ラベル `label(値)` として1回以上数えられたこと。
    /// 期待の一覧を手で書かないので、`Ignored` の理由を足したときに確かめ漏れない。足りなければ panic する。
    ///
    /// ```ignore
    /// cover.assert_labels_each(Ignore::ALL, |r| format!("{r:?}"));
    /// ```
    ///
    /// # Panics
    ///
    /// 一度も数えられなかったラベルがあるとき。
    pub fn assert_labels_each<T>(
        &self,
        values: impl IntoIterator<Item = T>,
        label: impl Fn(&T) -> String,
    ) {
        let expected: Vec<String> = values.into_iter().map(|v| label(&v)).collect();
        let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
        self.assert_labels(&expected);
    }

    /// 与えた決着の結果のラベルがどれも1回以上数えられたこと。足りなければ panic する。
    ///
    /// # Panics
    ///
    /// 一度も出なかった結果があるとき。
    pub fn assert_results(&self, expected: &[&str]) {
        let missing: Vec<&str> = expected
            .iter()
            .copied()
            .filter(|r| self.result_count(r) == 0)
            .collect();
        assert!(
            missing.is_empty(),
            "一度も出なかった決着の結果があります: {missing:?}\n出た結果: {:?}",
            self.results
        );
    }

    /// 与えたラベルがどれも1回以上数えられたこと。足りなければ panic する。
    ///
    /// # Panics
    ///
    /// 一度も数えられなかったラベルがあるとき。
    pub fn assert_labels(&self, expected: &[&str]) {
        let missing: Vec<&str> = expected
            .iter()
            .copied()
            .filter(|l| self.label_count(l) == 0)
            .collect();
        assert!(
            missing.is_empty(),
            "一度も出なかったラベルがあります: {missing:?}\n出たラベル: {:?}",
            self.labels
        );
    }
}

/// `Coverage::run_scenario` が数えたもの。
#[derive(Default)]
struct TapCounts {
    commands: Vec<&'static str>,
    events: Vec<String>,
    labels: Vec<String>,
    result: Option<String>,
}

/// `Coverage::run_scenario` が台本の実行に使う、数えるだけのランタイム(中身は `ValueRuntime`)。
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

/// イベントの種類の名前: `Debug` 表記の先頭の名前(`Moved { to: .. }` なら `Moved`、`Battle(..)` なら `Battle`)。
/// [`Coverage`] がイベントの種類を数えるときに使う。
pub fn event_kind<E: Debug>(event: &E) -> String {
    let mut name = LeadingName(String::new());
    // 名前が終わったところで書き込みを打ち切る(大きなイベントの残りは整形しない)
    let _ = write!(name, "{event:?}");
    name.0
}

/// 先頭の名前(英数字などと `_`)だけを受け取る書き込み先。ほかの文字が来たら `Err` で打ち切る。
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
