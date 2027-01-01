//! ランダムな操作列・遊び手による不変条件テスト([`Fuzz`])。

use std::collections::BTreeSet;
use std::fmt::{self, Debug, Write as _};

use omochabox::{Outcome, RuleSet, Status, StepRule, Traced};

use super::{Policy, Rng};
use crate::sync::fnv1a64;

type StartFn<'a, S> = Box<dyn FnMut(&mut Rng) -> S + 'a>;
type CheckFn<'a, C, S, E> = Box<dyn FnMut(Op<'_, C>, &S, &S, &[E]) -> Result<(), String> + 'a>;
type TraceFn<'a, S> = Box<dyn FnMut(&S) -> Vec<i64> + 'a>;
type OptionsFn<'a, S> = Box<dyn FnMut(&S) -> usize + 'a>;
type IgnoredFn<'a, E> = Box<dyn Fn(&[E]) -> bool + 'a>;
type ReachFn<'a, S> = Box<dyn FnMut(&S) -> String + 'a>;
type LabelInFn<'a, E, S> = Box<dyn Fn(&E, &S) -> Option<String> + 'a>;
type DiagFn<'a, D> = Box<dyn FnMut(&D) -> Result<(), String> + 'a>;

type OutcomeOf<R> = Outcome<<R as RuleSet>::State, <R as RuleSet>::Event>;
type RuleOf<R> = StepRule<<R as RuleSet>::State, OutcomeOf<R>>;
/// 操作1つを当てて検査した結果。
type Applied<R> = Result<OutcomeOf<R>, Broken<<R as RuleSet>::State>>;

/// 不変条件の検査([`Fuzz::check_op`])に渡す、直前の操作の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Op<'a, C> {
    /// コマンド
    Command(&'a C),
    /// `on_step` のルール1つ(`check_each_rule(true)`。既定)。値はルールの名前
    Rule(&'static str),
    /// ステップ全体(`check_each_rule(false)`)
    Step,
}

/// 最小化のために記録する操作(コマンドか1ステップ)。
#[derive(Clone)]
enum Replay<C> {
    Command(C),
    Step,
}

/// 最小化で操作列を流し直す回数の上限(大きな操作列で時間がかかりすぎないように)。
const SHRINK_LIMIT: usize = 2_000;

/// 検査で崩れた操作の記録。
struct Broken<S> {
    /// 崩れた検査(`check` なら空、`check_diag` なら「診断値の」)
    what: &'static str,
    /// 崩れた理由
    message: String,
    /// 理由の後に添える値(`check_diag` の診断値)
    detail: String,
    /// 操作の前の状態
    before: S,
}

/// ランダムな操作列による不変条件テスト。
pub struct Fuzz<'a, R: RuleSet> {
    seeds: Vec<u64>,
    steps: usize,
    /// 指定した確率(`None` なら既定: `command` は 1/2、`policy` は 1/1)
    command_chance: Option<(u64, u64)>,
    /// 遊び手(`policy`)を使うか
    uses_policy: bool,
    start: StartFn<'a, R::State>,
    command: Option<Box<dyn Policy<R> + 'a>>,
    cover_commands: bool,
    /// 生成漏れの検査から外すコマンドの名前
    uncovered: Vec<&'static str>,
    check: Option<CheckFn<'a, R::Command, R::State, R::Event>>,
    determinism: bool,
    each_rule: bool,
    no_steps: bool,
    status: Option<fn(&R::State) -> Status>,
    /// 生成したコマンドが1行の書式で往復できるかを確かめるか
    round_trip: bool,
    /// 1ステップの間に出せるコマンドの数の上限
    per_step: Option<usize>,
    /// 不変条件が崩れたとき、操作列を最小化するか
    shrink: bool,
    /// 途中の値を記録する関数(`trace`)
    trace: Option<TraceFn<'a, R::State>>,
    /// コマンドを選ぶ局面の有効手の数(`options`)
    options: Option<OptionsFn<'a, R::State>>,
    /// コマンドが無効だったかをイベントから決める関数(`ignored`)
    ignored: Option<IgnoredFn<'a, R::Event>>,
    /// 到達した状態の表記(`reach`)
    reach: Option<ReachFn<'a, R::State>>,
    /// イベントと直後の状態からラベルを作る関数(`labeler_in`)
    labeler_in: Option<LabelInFn<'a, R::Event, R::State>>,
    /// 診断値の検査(`check_diag`)
    check_diag: Option<DiagFn<'a, R::Diag>>,
}

/// 1つのシードでの実行結果。
#[non_exhaustive]
pub struct FuzzRun<R: RuleSet> {
    /// 実行したシード
    pub seed: u64,
    /// 最後の状態
    pub state: R::State,
    /// 最後の進行の状態(`#[rule(status)]` を宣言したとき。`stop_on_finished` の有無によらない)。結果のラベルは [`FuzzRun::result`]、
    /// 決着の属性・順位(`attributes` / `ranking`)はここから読む
    pub status: Option<Status>,
    /// 起きたイベント(順に)
    pub events: Vec<R::Event>,
    /// 行った操作の表記(コマンドの Debug 表記、またはステップのルール名)
    pub history: Vec<String>,
    /// 与えたコマンドと、そのときまでに進めたステップ数(台本の `@T`)。古い順
    pub commands: Vec<(u64, R::Command)>,
    /// 進めたステップ数の合計
    pub steps: u64,
    /// [`Fuzz::trace`] で記録した値の列(開始時と、ステップごと。`no_steps` ならコマンドごと)。
    /// `trace` を指定しなければ空。展開の推移は [`Swing`](super::Swing) で読む
    pub trace: Vec<Vec<i64>>,
    /// [`Fuzz::options`] で数えた、各コマンドを選んだ局面の有効手の数(`commands` と同じ順)。指定しなければ空
    pub options: Vec<usize>,
    /// [`Fuzz::ignored`] で決めた、各コマンドが無効だったか(`commands` と同じ順)。指定しなければ空。
    /// コマンドの使われ方は [`Choices`](super::Choices) で数える
    pub ignored: Vec<bool>,
    /// [`Fuzz::reach`] で記録した、到達した状態の表記のハッシュ(重複なし・小さい順)。指定しなければ空。
    /// 状態の広がりは [`Reach`](super::Reach) で数える
    pub reached: Vec<u64>,
    /// [`Fuzz::labeler_in`] で作ったラベル(起きた順)。指定しなければ空。
    /// [`Coverage::add_runs`](super::Coverage::add_runs) が数える
    pub labels: Vec<String>,
    /// 各コマンドの診断値(`commands` と同じ順)。`Traced` を返さないコマンドは `Diag::default()`
    pub diags: Vec<R::Diag>,
}

impl<'a, R> Default for Fuzz<'a, R>
where
    R: RuleSet,
    R::State: Clone + Debug + Default,
    R::Event: Clone + Debug,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, R> Fuzz<'a, R>
where
    R: RuleSet,
    R::State: Clone + Debug,
    R::Event: Clone + Debug,
{
    /// 既定: シード 1..=100、1シードあたり 100 手、コマンドとステップは半々、
    /// 初期状態は `R::State::default()`。
    pub fn new() -> Self
    where
        R::State: Default,
    {
        Self::from_start(|_| R::State::default())
    }

    /// 初期状態をシードごとに作る(`Default` が無い状態や、初期状態もばらつかせたいとき)。
    pub fn from_start(start: impl FnMut(&mut Rng) -> R::State + 'a) -> Self {
        Self {
            seeds: (1..=100).collect(),
            steps: 100,
            command_chance: None,
            uses_policy: false,
            start: Box::new(start),
            command: None,
            cover_commands: false,
            uncovered: Vec::new(),
            check: None,
            determinism: true,
            each_rule: true,
            no_steps: false,
            status: None,
            round_trip: true,
            per_step: None,
            shrink: true,
            trace: None,
            options: None,
            ignored: None,
            reach: None,
            labeler_in: None,
            check_diag: None,
        }
    }

    /// 1手がコマンドになる確率(指定がなければ既定)。
    fn chance(&self) -> (u64, u64) {
        self.command_chance
            .unwrap_or(if self.uses_policy { (1, 1) } else { (1, 2) })
    }

    /// 使うシード。
    pub fn seeds(mut self, seeds: impl IntoIterator<Item = u64>) -> Self {
        self.seeds = seeds.into_iter().collect();
        self
    }

    /// 1シードあたりの手数(1手 = コマンド1つ、または1ステップ)。
    ///
    /// ステップ数(ティック数)ではない。コマンドを選ぶ確率が 1/2 なら、進むステップはおよそ半分になる。
    /// 進めたステップ数は [`FuzzRun::steps`](FuzzRun) で読める。
    pub fn steps(mut self, steps: usize) -> Self {
        self.steps = steps;
        self
    }

    /// 1手がコマンドになる確率 `num / den`(残りはステップ)。既定は `command` なら 1/2、
    /// `policy` なら 1/1(遊び手が `None` を返せばステップになるので)。
    ///
    /// # Panics
    ///
    /// `num > den` か `den == 0` のとき。
    pub fn command_chance(mut self, num: u64, den: u64) -> Self {
        assert!(num <= den && den > 0, "確率は 0 以上 1 以下にしてください");
        self.command_chance = Some((num, den));
        self
    }

    /// ランダムなコマンドを作る関数。現在の状態を見て作れる(存在する id を選ぶなど)。
    ///
    /// 一度も生成されなかったコマンドがあると `run` が失敗する(足し忘れの検出)。
    /// 固定の手順や戦略で遊ばせたいときは [`Fuzz::policy`]。
    pub fn command(mut self, command: impl FnMut(&mut Rng, &R::State) -> R::Command + 'a) -> Self {
        self.command = Some(Box::new(command));
        self.cover_commands = true;
        self.uses_policy = false;
        self
    }

    /// 生成漏れの検査(`command`)から外すコマンドを、台本上の名前で指定する。
    ///
    /// 始めの局面([`Fuzz::from_start`])からは出せないコマンド(開始済みの局面での `start` など)に使う。
    /// 外したコマンドが使われたかは、別の `Fuzz` や台本と合わせて [`super::Coverage`] で確かめる。
    /// `COMMANDS` にない名前は panic する(打ち間違いの検出)。
    ///
    /// # Panics
    ///
    /// `COMMANDS` にない名前があるとき。
    pub fn uncovered(mut self, names: impl IntoIterator<Item = &'static str>) -> Self {
        for name in names {
            assert!(
                R::COMMANDS.iter().any(|spec| spec.name == name),
                "uncovered: 「{name}」というコマンドはありません(COMMANDS: {:?})",
                R::COMMANDS.iter().map(|s| s.name).collect::<Vec<_>>()
            );
            self.uncovered.push(name);
        }
        self
    }

    /// コマンドを選ぶ遊び手([`Policy`])を差し替える。`command` の代わりに使う(後に呼んだほうが有効)。
    ///
    /// 毎手、遊び手にコマンドを選ばせる(`command_chance` の既定は 1/1)。遊び手が `None` を返したら、
    /// その手は1ステップ進める。`command` と違い、全コマンドが生成されたかの検査はしない
    /// (固定の手順や戦略は、一部のコマンドだけを使うのが普通なので)。
    pub fn policy(mut self, policy: impl Policy<R> + 'a) -> Self {
        self.command = Some(Box::new(policy));
        self.cover_commands = false;
        self.uses_policy = true;
        self
    }

    /// 1ステップの間に出せるコマンドの数を `n` までにする。`n` 個出したら、遊び手・生成関数に
    /// 聞かずに1ステップ進める(聞かないので、その分の乱数も引かない)。
    ///
    /// ティック制のゲームで、遊び手を人の手の速さに近づけるとき(コマンドはステップを挟まずに何度でも入るので、
    /// 上限がないと1ティックに何手でも打てる)。席ごとの上限が要るときは遊び手の側で数える。
    /// [`Fuzz::no_steps`] と一緒には使わない(ステップがないので効かない)。
    ///
    /// # Panics
    ///
    /// `n == 0` のとき。
    pub fn commands_per_step(mut self, n: usize) -> Self {
        assert!(n > 0, "commands_per_step は 1 以上にしてください");
        self.per_step = Some(n);
        self
    }

    /// ステップを使わない(行動駆動のゲーム)。毎手、遊び手にコマンドを選ばせ
    /// (`command_chance` は使わない)、遊び手が `None` を返したらそのシードを終える。
    ///
    /// 1コマンドで時間が進み `on_step` を持たないゲームでは、ステップの手が何もしない空の手になるため。
    pub fn no_steps(mut self) -> Self {
        self.no_steps = true;
        self
    }

    /// 不変条件。操作の前の状態・後の状態・起きたイベントを受け取り、崩れていたら理由を返す。
    /// 直前の操作の種類(コマンドかステップか)で検査を変えるときは [`Fuzz::check_op`]。
    pub fn check(
        mut self,
        mut check: impl FnMut(&R::State, &R::State, &[R::Event]) -> Result<(), String> + 'a,
    ) -> Self {
        self.check = Some(Box::new(move |_, before, after, events| {
            check(before, after, events)
        }));
        self
    }

    /// 不変条件。[`Fuzz::check`] に、直前の操作の種類([`Op`]。コマンド・ルール1つ・ステップ全体)を
    /// 足したもの。「入力待ちのステップは状態を変えない」のように、操作によって成り立つ条件が
    /// 違うときに使う。後に呼んだほうが有効。
    pub fn check_op(
        mut self,
        check: impl FnMut(Op<'_, R::Command>, &R::State, &R::State, &[R::Event]) -> Result<(), String>
            + 'a,
    ) -> Self {
        self.check = Some(Box::new(check));
        self
    }

    /// 各シードを2回実行して結果が一致するかを確かめるか(既定: 確かめる)。
    /// 計測など、時間を半分にしたいときだけ止める。
    pub fn determinism(mut self, on: bool) -> Self {
        self.determinism = on;
        self
    }

    /// 決着(`Status::Finished`)したらそのシードの操作列を打ち切る(進行の状態は `#[rule(status)]` で宣言する)。
    /// 決着の後も操作を続けると、終わったゲームに無意味な操作を流すことになる。
    /// 決着の後(`GameOver` など)も確かめたいときは指定しない。どちらでも、最後の状態が決着していれば
    /// `FuzzRun::result` で結果のラベルを読める。
    ///
    /// # Panics
    ///
    /// ルール集合が `#[rule(status)]` を宣言していないとき。
    pub fn stop_on_finished(mut self) -> Self {
        assert!(
            R::HAS_STATUS,
            "stop_on_finished には、ルール集合で #[rule(status)] を宣言してください"
        );
        self.status = Some(R::status);
        self
    }

    /// 生成・選択したコマンドが、台本・通信の1行の書式で往復できるかを確かめるか(既定: 確かめる)。
    ///
    /// コマンドごとに `R::parse_line(&R::format_command(&c))` を読み直し、`Debug` の表記が元と同じかを比べる。
    /// 引数の型の `Display` と `FromStr` がずれている(台本に書いた値が別の値に読まれる)と失敗する。
    /// 計測などで時間を詰めたいときだけ止める。
    pub fn round_trip(mut self, on: bool) -> Self {
        self.round_trip = on;
        self
    }

    /// 不変条件が崩れたとき、操作列を最小化して失敗のメッセージに添えるか(既定: 最小化する)。
    ///
    /// 崩れた操作までの操作列(コマンドと1ステップ)から、崩れが再び起きる範囲で操作を取り除き、
    /// 短い再現手順を台本の形(コマンドの1行と `step N`)で出す。同じシードの初期状態から流し直し、
    /// 不変条件(`check` / `check_op`)だけを確かめる(遊び手・生成関数は呼ばない)。崩れの理由は
    /// 元と違ってもよい(どれかの不変条件が崩れれば再現とみなす)。`stop_on_finished` を指定していれば、
    /// 決着の後の操作は流さない。流し直しは最大 2,000 回。
    /// 最小化した手順は失敗のときにしか作らないので、通るテストの時間は変わらない。
    pub fn shrink(mut self, on: bool) -> Self {
        self.shrink = on;
        self
    }

    /// 1ステップの不変条件を、`on_step` のルール1つごとに確かめるか(既定: 確かめる)。
    ///
    /// `false` にすると、`ON_STEP` 全体を適用した後に1回だけ確かめる(`check` の `before` は
    /// ステップの前、`events` はステップ全体のイベント、履歴の操作名は `step`)。
    /// 手番の決定と勝敗の判定のようにルールを細かく分けたとき、ルールの間の中途半端な状態では
    /// 成り立たない不変条件を、ステップ単位で書きたい場合に使う。
    /// コマンドは常に1つごとに確かめる。
    ///
    /// ルール1つごとに確かめるときは、ルールごとに状態を複製する。状態が大きいゲーム
    /// (地形を持つなど)で遅いときは `false` にすると、複製はステップあたり1回になる。
    pub fn check_each_rule(mut self, on: bool) -> Self {
        self.each_rule = on;
        self
    }

    /// 途中の値を記録する(計測用)。開始時と、ステップを1つ進めるごと(`no_steps` ならコマンドごと)に
    /// `f(&state)` を呼び、[`FuzzRun::trace`] に残す。
    ///
    /// 値は陣営・席ごとの優勢度(体力の合計・得点など。大きいほど優勢)を並べたもの。何を優勢と見なすかは
    /// 利用者が決める。逆転回数・接戦の割合などは [`Swing`](super::Swing) で数える。
    ///
    /// ```ignore
    /// let runs = Fuzz::<Rules>::new()
    ///     .policy(Match::new(red, blue))
    ///     .trace(|s: &Battlefield| vec![s.strength(Team::Red), s.strength(Team::Blue)])
    ///     .stop_on_finished()
    ///     .run();
    /// let tally = Tally::of(&runs).swings(&runs, 10);
    /// ```
    pub fn trace(mut self, f: impl FnMut(&R::State) -> Vec<i64> + 'a) -> Self {
        self.trace = Some(Box::new(f));
        self
    }

    /// コマンドを選ぶ局面の有効手の数を記録する(計測用)。遊び手がコマンドを選ぶたびに、選ぶ前の状態で
    /// `f(&state)` を呼び、[`FuzzRun::options`] に残す。何を有効手と数えるか(ゲームの「選べる操作」の数など)は
    /// 利用者が決める。分布は [`Choices`](super::Choices) で出す。
    pub fn options(mut self, f: impl FnMut(&R::State) -> usize + 'a) -> Self {
        self.options = Some(Box::new(f));
        self
    }

    /// コマンドが無効だったかを、そのコマンドが出したイベントから決める(計測用。`Ignored` のイベントが出たか、など)。
    /// 結果は [`FuzzRun::ignored`] に残り、[`Choices`](super::Choices) が無効操作の割合を出す。
    pub fn ignored(mut self, f: impl Fn(&[R::Event]) -> bool + 'a) -> Self {
        self.ignored = Some(Box::new(f));
        self
    }

    /// 到達した状態を記録する(計測用)。開始時と、操作(コマンド1つ・1ステップ)のたびに `f(&state)` を呼び、
    /// その表記のハッシュ(FNV-1a 64bit)を [`FuzzRun::reached`] に重複なしで残す。異なる状態の数・実行を足すごとの
    /// 増え方は [`Reach`](super::Reach) で数える。
    ///
    /// 同じ表記を返す状態は同じ状態と数える。状態の全部を区別するなら `|s| format!("{s:?}")`、
    /// 遊びに効かない差(タイマー・乱数の内部状態など)を落とすなら、残したい項目だけを書き出す
    /// ([`Diagram::label`](crate::diagram::Diagram::label) と同じ考え方)。
    ///
    /// ```ignore
    /// let runs = Fuzz::<Rules>::from_start(start(2))
    ///     .policy(Builders)
    ///     .reach(|g: &Game| format!("{:?}", view(g, None)))
    ///     .run();
    /// println!("{}", Reach::of(&runs));
    /// ```
    pub fn reach(mut self, f: impl FnMut(&R::State) -> String + 'a) -> Self {
        self.reach = Some(Box::new(f));
        self
    }

    /// 起きたイベントごとに、イベントとその直後の状態からラベルを作り、[`FuzzRun::labels`] に残す。
    /// `None` を返したイベントは残さない。`Ignored` の理由を局面ごとに数えるなど、イベントだけでは決まらない
    /// ラベルに使う。[`Coverage::add_runs`](super::Coverage::add_runs) が数え、台本は同じ関数を
    /// [`Coverage::labeler_in`](super::Coverage::labeler_in) に渡して数える。
    ///
    /// 記録は実行ごとに残るので、決定論の確認の2回目の実行で数が2倍になることはない
    /// (外の変数に数える `check_op` の中の集計とは違う)。
    pub fn labeler_in(mut self, f: impl Fn(&R::Event, &R::State) -> Option<String> + 'a) -> Self {
        self.labeler_in = Some(Box::new(f));
        self
    }

    /// コマンドの診断値(`Traced` の `diag`)の不変条件。コマンドのたびに診断値を受け取り、
    /// 崩れていたら理由を返す。崩れたときは `check` と同じく再現手順を最小化して添える。
    /// 診断値は [`FuzzRun::diags`] にも残る(計測用)。
    ///
    /// ```ignore
    /// Fuzz::<Rules>::new()
    ///     .command(random)
    ///     .check_diag(|d: &Diag| if d.triggers < LIMIT { Ok(()) } else { Err(format!("きっかけが {}", d.triggers)) })
    ///     .run();
    /// ```
    pub fn check_diag(mut self, f: impl FnMut(&R::Diag) -> Result<(), String> + 'a) -> Self {
        self.check_diag = Some(Box::new(f));
        self
    }

    /// すべてのシードで実行する。不変条件が崩れたら panic する。
    ///
    /// # Panics
    ///
    /// 不変条件・決定論・コマンドの往復(`round_trip`)が崩れたとき、`command` の生成関数が
    /// 一度も作らなかったコマンド(仕込みと `uncovered` を除く)があるとき。
    pub fn run(&mut self) -> Vec<FuzzRun<R>> {
        let mut generated = BTreeSet::new();
        let seeds = self.seeds.clone();
        let runs = seeds
            .into_iter()
            .map(|seed| {
                let run = self.run_seed(seed, &mut generated);
                if self.determinism {
                    let again = self.run_seed(seed, &mut BTreeSet::new());
                    if let Err(message) = same_run(&run, &again) {
                        panic!(
                            "決定論が崩れました: 同じシード・同じ操作列で結果が変わりました\n\
                             seed={seed} {message}\n\
                             原因の候補: HashMap/HashSet の反復順、時刻の取得、外部の乱数、\
                             ルール外の可変な状態、command の生成関数が乱数と状態以外に依存している"
                        );
                    }
                }
                run
            })
            .collect();

        let chance = self.chance();
        let commands_used = self.no_steps || chance.0 > 0;
        if self.command.is_some() && self.cover_commands && commands_used {
            let missing: Vec<&str> = R::COMMANDS
                .iter()
                .filter(|spec| !spec.staging)
                .map(|spec| spec.name)
                .filter(|name| !generated.contains(name) && !self.uncovered.contains(name))
                .collect();
            assert!(
                missing.is_empty(),
                "ランダム操作列で一度も生成されなかったコマンドがあります: {missing:?}\n\
                 command に渡した生成関数に足してください(始めの局面から出せないなら uncovered で外す)"
            );
        }
        runs
    }

    /// シードを順に試し、`wanted` を満たした最初の実行を返す(なければ `None`)。
    ///
    /// 台本の題材に「クリアする」「会心が出る」などの条件を満たすシードを探すとき。
    /// 各シードは1回だけ流す(決定論の確認と生成漏れの検査はしない)。不変条件は確かめる。
    /// 見つけた実行は [`FuzzRun::scenario`] で台本にできる。
    pub fn find(&mut self, mut wanted: impl FnMut(&FuzzRun<R>) -> bool) -> Option<FuzzRun<R>> {
        let seeds = self.seeds.clone();
        seeds
            .into_iter()
            .map(|seed| self.run_seed(seed, &mut BTreeSet::new()))
            .find(|run| wanted(run))
    }

    fn run_seed(&mut self, seed: u64, generated: &mut BTreeSet<&'static str>) -> FuzzRun<R> {
        if let Some(policy) = &mut self.command {
            policy.reset(); // 状態を持つ遊び手を、シードごと・2回目の実行ごとに最初に戻す
        }
        let mut rng = Rng::new(seed);
        let mut state = (self.start)(&mut rng);
        let mut log = Log::new(format!("開始 {state:?}"));
        let mut commands: Vec<(u64, R::Command)> = Vec::new();
        let mut steps = 0u64;
        let chance = self.chance();
        let mut since_step = 0usize;
        self.record_trace(&mut log, &state);
        self.record_reach(&mut log, &state);

        for step in 0..self.steps {
            if self.status.is_some_and(|f| f(&state).is_finished()) {
                break;
            }
            let at_limit = !self.no_steps && self.per_step.is_some_and(|n| since_step >= n);
            let chosen = match &mut self.command {
                Some(policy) if !at_limit && (self.no_steps || rng.chance(chance.0, chance.1)) => {
                    policy.choose(&mut rng, &state)
                }
                _ => None,
            };
            if chosen.is_none() && self.no_steps {
                break; // 行動駆動: 遊び手が手を選ばなければ終わり
            }
            let stepped = chosen.is_none();
            match chosen {
                Some(command) => {
                    let label = format!("{command:?}");
                    if self.round_trip {
                        check_round_trip::<R>(seed, step, &command, &label);
                    }
                    generated.insert(R::command_name(&command));
                    since_step += 1;
                    let staged = R::is_staging(&command);
                    let applied = self.apply_command(Some(&mut log), state, &command);
                    commands.push((steps, command));
                    state = match applied {
                        Ok(out) => self.after_op(&mut log, label, staged, out),
                        Err(broken) => {
                            let message = failed(broken, (seed, step, &label), &log.history);
                            self.fail(seed, replay_ops(&commands, steps), &message)
                        }
                    };
                }
                None => {
                    steps += 1;
                    since_step = 0;
                    for part in StepPart::<R>::all(self.each_rule) {
                        state = match self.apply_step(part, state) {
                            Ok(out) => {
                                self.after_op(&mut log, part.label().to_string(), false, out)
                            }
                            Err(broken) => {
                                let at = (seed, step, part.label());
                                let message = failed(broken, at, &log.history);
                                self.fail(seed, replay_ops(&commands, steps), &message)
                            }
                        };
                    }
                }
            }
            self.record_reach(&mut log, &state);
            if stepped || self.no_steps {
                self.record_trace(&mut log, &state);
            }
        }
        // 打ち切らない実行でも、`#[rule(status)]` があれば最後の進行の状態を残す
        let status = R::HAS_STATUS.then(|| R::status(&state));
        FuzzRun {
            seed,
            state,
            status,
            events: log.events,
            history: log.history,
            commands,
            steps,
            trace: log.trace,
            options: log.options,
            ignored: log.ignored,
            reached: log.reached.into_iter().collect(),
            labels: log.labels,
            diags: log.diags,
        }
    }

    /// 不変条件が崩れた実行を、最小化した再現手順を添えて落とす(`shrink` が有効なとき)。
    fn fail(&mut self, seed: u64, ops: Vec<Replay<R::Command>>, message: &str) -> ! {
        let shrunk = if self.shrink {
            self.shrink_ops(seed, ops)
        } else {
            String::new()
        };
        panic!("{message}{shrunk}");
    }

    /// 操作1つの後: ラベルを数え(`labeler_in`)、遊び手に起きたことを渡し(`Policy::observe`。
    /// 仕込みのコマンドの後なら `observe_staged`)、履歴とイベントに足して、次の状態を返す。
    fn after_op(
        &mut self,
        log: &mut Log<R>,
        label: String,
        staged: bool,
        out: OutcomeOf<R>,
    ) -> R::State {
        let Outcome { state, events, .. } = out;
        if let Some(f) = &self.labeler_in {
            log.labels
                .extend(events.iter().filter_map(|e| f(e, &state)));
        }
        if let Some(policy) = &mut self.command {
            if staged {
                policy.observe_staged(&state, &events);
            } else {
                policy.observe(&state, &events);
            }
        }
        log.events.extend(events);
        log.history.push(label);
        state
    }

    /// 到達した状態を記録する(`reach` を指定したとき)。
    fn record_reach(&mut self, log: &mut Log<R>, state: &R::State) {
        if let Some(f) = &mut self.reach {
            log.reached.insert(fnv1a64(f(state).as_bytes()));
        }
    }

    /// 途中の値を記録する(`trace` を指定したとき)。
    fn record_trace(&mut self, log: &mut Log<R>, state: &R::State) {
        if let Some(f) = &mut self.trace {
            log.trace.push(f(state));
        }
    }

    /// コマンドを当て、不変条件(`check_diag`・`check`)を確かめる。`log` があれば、有効手の数(`options`)と
    /// 無効だったか(`ignored`)と診断値を記録する(最小化の流し直しでは渡さない)。
    fn apply_command(
        &mut self,
        log: Option<&mut Log<R>>,
        state: R::State,
        command: &R::Command,
    ) -> Applied<R> {
        let available = match &mut self.options {
            Some(f) if log.is_some() => Some(f(&state)),
            _ => None,
        };
        // 前の状態は検査にだけ使う。検査がなければ複製しない
        let checked = self.check.is_some() || self.check_diag.is_some();
        let before = checked.then(|| state.clone());
        let Traced { outcome, diag } = R::handle_traced(state, command.clone());
        if let Some(before) = before {
            if let Some(Err(message)) = self.check_diag.as_mut().map(|f| f(&diag)) {
                return Err(Broken {
                    what: "診断値の",
                    message,
                    detail: format!("\n診断値: {diag:?}"),
                    before,
                });
            }
            self.inspect(Op::Command(command), before, &outcome)?;
        }
        if let Some(log) = log {
            log.options.extend(available);
            if let Some(f) = &self.ignored {
                log.ignored.push(f(&outcome.events));
            }
            log.diags.push(diag);
        }
        Ok(outcome)
    }

    /// ステップの1区切りを当て、不変条件(`check`)を確かめる。
    fn apply_step(&mut self, part: StepPart<R>, state: R::State) -> Applied<R> {
        let before = self.check.is_some().then(|| state.clone());
        let (op, out) = match part {
            StepPart::Rule(rule) => (Op::Rule(rule.name), (rule.apply)(state)),
            StepPart::Whole => (Op::Step, R::step(state)),
        };
        if let Some(before) = before {
            self.inspect(op, before, &out)?;
        }
        Ok(out)
    }

    /// 不変条件(`check`)を確かめる。
    fn inspect(
        &mut self,
        op: Op<'_, R::Command>,
        before: R::State,
        out: &OutcomeOf<R>,
    ) -> Result<(), Broken<R::State>> {
        match &mut self.check {
            Some(check) => check(op, &before, &out.state, &out.events).map_err(|message| Broken {
                what: "",
                message,
                detail: String::new(),
                before,
            }),
            None => Ok(()),
        }
    }
}

/// 1ステップの区切り: `on_step` のルール1つか、ステップ全体(`check_each_rule(false)`)。
/// 区切りごとに当ててすぐ検査するので、不変条件を崩したルールの次のルールへは進まない。
enum StepPart<R: RuleSet> {
    Rule(&'static RuleOf<R>),
    Whole,
}

impl<R: RuleSet> Clone for StepPart<R> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<R: RuleSet> Copy for StepPart<R> {}

impl<R: RuleSet> StepPart<R> {
    /// 1ステップの区切りを、当てる順に並べる。
    fn all(each_rule: bool) -> impl Iterator<Item = StepPart<R>> {
        let rules: &'static [RuleOf<R>] = if each_rule { R::ON_STEP } else { &[] };
        let whole = (!each_rule).then_some(StepPart::Whole);
        rules.iter().map(StepPart::Rule).chain(whole)
    }

    /// 履歴に残す操作の表記
    fn label(self) -> &'static str {
        match self {
            StepPart::Rule(rule) => rule.name,
            StepPart::Whole => "step",
        }
    }
}

/// 不変条件が崩れたときのメッセージ。`at` は (シード, 手, 操作の表記)。
fn failed<S: Debug>(
    broken: Broken<S>,
    (seed, step, label): (u64, usize, &str),
    history: &[String],
) -> String {
    let Broken {
        what,
        message,
        detail,
        before,
    } = broken;
    format!(
        "{what}不変条件が崩れました: {message}{detail}\n\
         seed={seed} 手={step} 操作={label}\n\
         直前の状態: {before:?}\n\
         履歴(古い順、最大30件):\n{}",
        recent(history, 30)
    )
}

/// 1回の実行の記録(履歴とイベント、計測用の `trace` / `options` / `ignored` / `reach` / `labeler_in`)。
struct Log<R: RuleSet> {
    history: Vec<String>,
    events: Vec<R::Event>,
    trace: Vec<Vec<i64>>,
    options: Vec<usize>,
    ignored: Vec<bool>,
    reached: BTreeSet<u64>,
    labels: Vec<String>,
    diags: Vec<R::Diag>,
}

impl<R: RuleSet> Log<R> {
    fn new(start: String) -> Self {
        Log {
            history: vec![start],
            events: Vec::new(),
            trace: Vec::new(),
            options: Vec::new(),
            ignored: Vec::new(),
            reached: BTreeSet::new(),
            labels: Vec::new(),
            diags: Vec::new(),
        }
    }
}

impl<'a, R> Fuzz<'a, R>
where
    R: RuleSet,
    R::State: Clone + Debug,
    R::Event: Clone + Debug,
{
    /// 崩れた操作までの操作列 `ops` を最小化し、失敗のメッセージに添える文を返す。
    fn shrink_ops(&mut self, seed: u64, ops: Vec<Replay<R::Command>>) -> String {
        let original = ops.len();
        let mut budget = SHRINK_LIMIT;
        let Some((mut best, mut message)) = self.replay(seed, &ops) else {
            return "\n(最小化: 流し直しても崩れが再現しませんでした)".to_string();
        };
        // 取り除く幅を半分ずつにしながら、崩れが残る限り取り除く(delta debugging の簡易版)
        let mut chunk = best.len() / 2;
        while chunk >= 1 && budget > 0 {
            let mut i = 0;
            let mut removed = false;
            while i < best.len() && budget > 0 {
                let end = (i + chunk).min(best.len());
                let candidate: Vec<Replay<R::Command>> =
                    best[..i].iter().chain(&best[end..]).cloned().collect();
                budget -= 1;
                match self.replay(seed, &candidate) {
                    Some((ops, m)) => {
                        best = ops;
                        message = m;
                        removed = true;
                    }
                    None => i += chunk,
                }
            }
            if !removed {
                chunk /= 2;
            }
        }
        let note = if budget == 0 {
            "。流し直しの上限に達したので、まだ縮められるかもしれません"
        } else {
            ""
        };
        format!(
            "\n最小化した再現手順({original} 手 → {} 手{note}。seed={seed} の初期状態から):\n{}\
             最小化した手順での崩れ: {message}",
            best.len(),
            replay_scenario::<R>(&best)
        )
    }

    /// 同じシードの初期状態から `ops` を流し、不変条件が崩れたら崩れた操作までの操作列と理由を返す。
    fn replay(
        &mut self,
        seed: u64,
        ops: &[Replay<R::Command>],
    ) -> Option<(Vec<Replay<R::Command>>, String)> {
        if self.check.is_none() && self.check_diag.is_none() {
            return None;
        }
        let mut rng = Rng::new(seed);
        let mut state = (self.start)(&mut rng);
        for (i, op) in ops.iter().enumerate() {
            if self.status.is_some_and(|f| f(&state).is_finished()) {
                return None;
            }
            match op {
                Replay::Command(command) => match self.apply_command(None, state, command) {
                    Ok(out) => state = out.state,
                    Err(broken) => {
                        let at = R::format_command(command);
                        let why = format!("{}(操作: {at})", broken.message);
                        return Some((ops[..=i].to_vec(), why));
                    }
                },
                Replay::Step => {
                    for part in StepPart::<R>::all(self.each_rule) {
                        state = match self.apply_step(part, state) {
                            Ok(out) => out.state,
                            Err(broken) => {
                                let at = match part {
                                    StepPart::Whole => "step".to_string(),
                                    StepPart::Rule(rule) => format!("step(ルール {})", rule.name),
                                };
                                let why = format!("{}(操作: {at})", broken.message);
                                return Some((ops[..=i].to_vec(), why));
                            }
                        };
                    }
                }
            }
        }
        None
    }
}

/// 記録したコマンド(与えたときまでのステップ数つき)と進めたステップ数から、操作列を組み立てる。
fn replay_ops<C: Clone>(commands: &[(u64, C)], steps: u64) -> Vec<Replay<C>> {
    let mut ops = Vec::new();
    let mut tick = 0;
    for (at, command) in commands {
        ops.extend((tick..*at).map(|_| Replay::Step));
        ops.push(Replay::Command(command.clone()));
        tick = *at;
    }
    ops.extend((tick..steps).map(|_| Replay::Step));
    ops
}

/// 最小化した操作列を台本の形にする(続くステップは `step N` にまとめる)。
fn replay_scenario<R: RuleSet>(ops: &[Replay<R::Command>]) -> String {
    let mut out = String::new();
    let mut pending = 0u64;
    let flush = |out: &mut String, pending: &mut u64| {
        if *pending > 0 {
            out.push_str(&format!("  step {pending}\n"));
            *pending = 0;
        }
    };
    for op in ops {
        match op {
            Replay::Command(c) => {
                flush(&mut out, &mut pending);
                out.push_str(&format!("  {}\n", R::format_command(c)));
            }
            Replay::Step => pending += 1,
        }
    }
    flush(&mut out, &mut pending);
    out
}

impl<R: RuleSet> FuzzRun<R> {
    /// 決着した結果のラベル(最後の状態が決着していれば。`stop_on_finished` の有無によらない)。勝率などの集計に使う。
    /// `status` の [`Status::result`] と同じ
    pub fn result(&self) -> Option<&str> {
        self.status.as_ref().and_then(Status::result)
    }

    /// 履歴を1行1操作の文字列にする(失敗時のメッセージ用)。
    pub fn history_text(&self) -> String {
        recent(&self.history, usize::MAX)
    }

    /// 操作列を台本にする。コマンドは `@T <コマンド>`(T はそれまでのステップ数。
    /// 前の行と同じ T なら `@T` を省く)、最後のコマンドの後に残ったステップは `step N`。
    ///
    /// 初期状態は台本の既定(`Default`)と同じであること(`from_start` でばらつかせた初期状態は台本に出ない)。
    pub fn scenario(&self) -> String {
        let mut out = String::new();
        let mut tick = 0u64;
        for (at, command) in &self.commands {
            if *at != tick {
                out.push_str(&format!("@{at} "));
            }
            tick = *at;
            out.push_str(&R::format_command(command));
            out.push('\n');
        }
        if self.steps > tick {
            out.push_str(&format!("step {}\n", self.steps - tick));
        }
        out
    }
}

/// コマンド(`label` はその `Debug` 表記)が1行の書式で往復できるか。できなければ panic する。
fn check_round_trip<R: RuleSet>(seed: u64, step: usize, command: &R::Command, label: &str) {
    if let Err(message) = round_trip_error::<R>(command, label) {
        panic!("{message}\nseed={seed} 手={step}(止めるなら Fuzz::round_trip(false))");
    }
}

/// コマンドを1行の書式(`format_command`)にして読み直し(`parse_line`)、元と同じ値になることを確かめる。
///
/// 同じかは `Debug` の表記で比べる。[`Fuzz`] は生成したコマンドで自動で確かめるので、
/// これは境界の値(負の座標・空白を含む文字列など)を手で確かめるときに使う。
///
/// # Panics
///
/// 読み直した値が元と違うか、読み直せないとき。
pub fn assert_round_trip<R: RuleSet>(command: R::Command) {
    if let Err(message) = round_trip_error::<R>(&command, &format!("{command:?}")) {
        panic!("{message}");
    }
}

fn round_trip_error<R: RuleSet>(command: &R::Command, expected: &str) -> Result<(), String> {
    let line = R::format_command(command);
    let hint = "引数の型の Display と FromStr が対になっているか確かめてください";
    match R::parse_line(&line) {
        Ok(parsed) => {
            if shows_as(&parsed, expected) {
                Ok(())
            } else {
                Err(format!(
                    "コマンドが1行の書式で往復できません: 「{line}」を読み直すと別の値になります\n  元: {expected}\n  読み直し: {parsed:?}\n{hint}"
                ))
            }
        }
        Err(e) => Err(format!(
            "コマンドが1行の書式で往復できません: 「{line}」を読み直せません: {e}\n  元: {expected}\n{hint}"
        )),
    }
}

/// 2回の実行結果を比べ、最初に食い違った箇所を返す。
fn same_run<R>(a: &FuzzRun<R>, b: &FuzzRun<R>) -> Result<(), String>
where
    R: RuleSet,
    R::State: Debug,
    R::Event: Debug,
{
    if let Some(i) = first_diff(&a.history, &b.history) {
        return Err(format!(
            "{i}番目の操作が違います\n  1回目: {:?}\n  2回目: {:?}",
            a.history.get(i),
            b.history.get(i)
        ));
    }
    // 1件ずつ、使い回す文字列に書いて比べる(全部のイベントの表記を2回分持たない)
    let mut shown = String::new();
    for i in 0..a.events.len().max(b.events.len()) {
        let (x, y) = (a.events.get(i), b.events.get(i));
        if let (Some(x), Some(y)) = (x, y) {
            shown.clear();
            write!(shown, "{x:?}").expect("String への書き込みは失敗しない");
            if shows_as(y, &shown) {
                continue;
            }
        }
        let text = |e: Option<&R::Event>| e.map(|e| format!("{e:?}"));
        return Err(format!(
            "{i}番目のイベントが違います\n  1回目: {:?}\n  2回目: {:?}",
            text(x),
            text(y)
        ));
    }
    let state = format!("{:?}", a.state);
    if !shows_as(&b.state, &state) {
        return Err(format!(
            "最後の状態が違います\n  1回目: {state}\n  2回目: {:?}",
            b.state
        ));
    }
    Ok(())
}

/// 値の `Debug` 表記が `expected` と同じか(文字列を作らずに比べ、違ったところで打ち切る)。
fn shows_as<T: Debug>(value: &T, expected: &str) -> bool {
    struct Rest<'a>(&'a str);
    impl fmt::Write for Rest<'_> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            self.0 = self.0.strip_prefix(s).ok_or(fmt::Error)?;
            Ok(())
        }
    }
    let mut rest = Rest(expected);
    write!(rest, "{value:?}").is_ok() && rest.0.is_empty()
}

fn first_diff(a: &[String], b: &[String]) -> Option<usize> {
    (0..a.len().max(b.len())).find(|&i| a.get(i) != b.get(i))
}

fn recent(history: &[String], max: usize) -> String {
    let skip = history.len().saturating_sub(max);
    history[skip..]
        .iter()
        .map(|h| format!("  {h}"))
        .collect::<Vec<_>>()
        .join("\n")
}
