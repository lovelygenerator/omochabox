//! `#[rules]` が生成するコードが使う、ルール宣言の共通の型。
//!
//! 中身は役割ごとのファイルに分けているが、公開するパスは `omochabox::rule::…` のまま
//! (生成コードが `::omochabox::rule::…` を参照する)。

use std::fmt;

mod parse;
mod status;
mod visibility;

pub use parse::{
    parse_arg, quote_arg, split_line, ParseCommandError, ParseKeyError, SplitLineError,
};
pub(crate) use parse::{push_quoted, Words};
pub use status::{AttrValue, Status};
pub use visibility::{Observe, Scope, Seen, Visibility};

/// ルール判断の結果: 新しい状態と、起きた出来事。どの集約でも同じ形。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Outcome<S, E> {
    /// ルール適用後の新しい状態
    pub state: S,
    /// 起きた出来事(起きた順)。何も起きなければ空
    pub events: Vec<E>,
}

impl<S, E> Outcome<S, E> {
    /// 状態だけを返す。出来事は起きなかった
    pub fn unchanged(state: S) -> Self {
        Self {
            state,
            events: Vec::new(),
        }
    }

    /// 出来事を1つ伴う結果を返す
    pub fn only_event(state: S, event: E) -> Self {
        Self {
            state,
            events: vec![event],
        }
    }

    /// 出来事を `events` の後ろに足して、新しい状態を返す。
    ///
    /// テストで状態を受け渡しながら出来事を集めるときに使う:
    /// `s = Rules::step(s).collect_into(&mut events);`
    pub fn collect_into(self, events: &mut Vec<E>) -> S {
        events.extend(self.events);
        self.state
    }

    /// 続けてもう1つのルールを適用する(順の合成)。出来事はこの結果の後ろにつなげる。
    ///
    /// `S -> Outcome<S, E>` の関数を順に並べるときに使う。
    ///
    /// ```
    /// use omochabox::Outcome;
    ///
    /// fn add(n: u32) -> Outcome<u32, &'static str> {
    ///     Outcome::only_event(n + 1, "added")
    /// }
    /// fn double(n: u32) -> Outcome<u32, &'static str> {
    ///     Outcome::only_event(n * 2, "doubled")
    /// }
    ///
    /// let out = add(1).then(double);
    /// assert_eq!(out.state, 4);
    /// assert_eq!(out.events, ["added", "doubled"]);
    /// ```
    pub fn then(self, rule: impl FnOnce(S) -> Outcome<S, E>) -> Outcome<S, E> {
        let mut events = self.events;
        let next = rule(self.state);
        events.extend(next.events);
        Outcome {
            state: next.state,
            events,
        }
    }

    /// 状態を写す。出来事はそのまま。
    ///
    /// 部分(集約のフィールド・入れ子のルール集合)の結果を、全体の状態に戻すときに使う
    /// (持ち上げ。[`map_events`](Self::map_events) と組にする)。
    pub fn map_state<T>(self, f: impl FnOnce(S) -> T) -> Outcome<T, E> {
        Outcome {
            state: f(self.state),
            events: self.events,
        }
    }

    /// 出来事を1つずつ写す。状態はそのまま。
    ///
    /// 部分のルールの出来事を、全体のイベントの型に包むときに使う(`.map_events(Event::Battle)`)。
    ///
    /// ```
    /// use omochabox::Outcome;
    ///
    /// #[derive(Debug, PartialEq)]
    /// enum Event {
    ///     Inner(&'static str),
    /// }
    /// struct Whole {
    ///     part: u32,
    /// }
    ///
    /// let part = Outcome::only_event(3_u32, "moved");
    /// let whole = part
    ///     .map_events(Event::Inner)
    ///     .map_state(|part| Whole { part });
    /// assert_eq!(whole.state.part, 3);
    /// assert_eq!(whole.events, [Event::Inner("moved")]);
    /// ```
    pub fn map_events<E2>(self, f: impl FnMut(E) -> E2) -> Outcome<S, E2> {
        Outcome {
            state: self.state,
            events: self.events.into_iter().map(f).collect(),
        }
    }
}

/// 診断値つきのルールの結果: 結果(`Outcome`)と、1コマンドの中で数えた診断値 `diag`。
///
/// 連鎖の段数・きっかけの処理数のように、不変条件や計測で確かめたいが、状態にもイベントにも
/// 載せたくない値を返す。診断値を返したいコマンドだけ、戻り値をこの型の別名にする
/// (`pub type Traced = omochabox::Traced<状態, イベント, 診断値>;`)。ほかのルールは `Outcome` のまま。
///
/// 診断値は [`RuleSet::handle_traced`] だけが返し、`handle`(台本・ランタイム・描画が呼ぶ)では捨てる。
/// テスト補助(`Fuzz::check_diag`・`FuzzRun::diags`・`Driver::last_diag`)が受け取る。
///
/// ```
/// use omochabox::{Outcome, Traced};
///
/// let traced: Traced<u32, &str, u8> = Traced::new(Outcome::only_event(3, "chained"), 2);
/// assert_eq!(traced.diag, 2);
/// assert_eq!(traced.outcome.state, 3);
/// ```
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Traced<S, E, D> {
    /// ルールの結果(状態とイベント)
    pub outcome: Outcome<S, E>,
    /// 診断値(状態・イベント・ログには出ない)
    pub diag: D,
}

impl<S, E, D> Traced<S, E, D> {
    /// 結果と診断値を組にする。
    pub fn new(outcome: Outcome<S, E>, diag: D) -> Self {
        Self { outcome, diag }
    }
}

impl<S, E, D: Default> From<Outcome<S, E>> for Traced<S, E, D> {
    /// 診断値のない結果(診断値は `Default`)。
    fn from(outcome: Outcome<S, E>) -> Self {
        Self::new(outcome, D::default())
    }
}

/// 戻り値の型 `Traced`(別名でもよい)から、状態・イベント・診断値の型を取り出すための補助。
/// `#[rules]` が生成するコードが使う。利用者が直接使うものではない。
#[doc(hidden)]
pub trait TracedParts {
    /// 状態の型
    type State;
    /// 出来事の型
    type Event;
    /// 診断値の型
    type Diag;
}

impl<S, E, D> TracedParts for Traced<S, E, D> {
    type State = S;
    type Event = E;
    type Diag = D;
}

/// `#[rules]` が生成するルール集合。外周(実行器・CLI・テスト)はこのトレイト越しに
/// ルールを扱うので、集約ごとに外周を書き直さなくてよい。
pub trait RuleSet {
    /// 集約の状態の型
    type State: 'static;
    /// ルールが返す出来事(ドメインイベント)の型
    type Event: 'static;
    /// 外から与える操作(`#[rules]` が enum として生成する)
    type Command: Clone + fmt::Debug;
    /// コマンドの診断値の型。`Traced` を返すコマンドがあればその診断値の型、なければ `()`
    /// (`#[rules]` が生成する。手で実装するときは `type Diag = ();`)
    type Diag: Default + Clone + fmt::Debug + 'static;
    /// コマンドの一覧(名前と引数名)。
    const COMMANDS: &'static [CommandSpec];
    /// 毎ステップ(ターン制なら毎ターン、リアルタイムなら毎ティック)適用するルール(`order` の昇順)。
    const ON_STEP: &'static [RuleOf<Self::State, Self::Event>];
    /// コマンドを状態に適用する。コマンドの種類ごとに対応するルール関数へ振り分ける
    fn handle(state: Self::State, command: Self::Command) -> Outcome<Self::State, Self::Event>;
    /// コマンドを状態に適用し、結果と診断値を返す。`Traced` を返すコマンドはその診断値、
    /// ほかは `Diag::default()`。テスト補助(`Fuzz`・`Driver`)が呼ぶ。既定は `handle` に既定の診断値を添える。
    fn handle_traced(
        state: Self::State,
        command: Self::Command,
    ) -> Traced<Self::State, Self::Event, Self::Diag> {
        Traced::from(Self::handle(state, command))
    }
    /// コマンド名(ルール関数名)。
    fn command_name(command: &Self::Command) -> &'static str;
    /// 名前と引数の文字列からコマンドを作る(台本・CLI用)
    ///
    /// # Errors
    ///
    /// その名前のコマンドがなければ `UnknownCommand`、引数の数が合わなければ `WrongArgCount`、
    /// 引数を読めなければ `BadArg`。
    fn parse_command(name: &str, args: &[&str]) -> Result<Self::Command, ParseCommandError>;
    /// コマンドを `<名前> <引数>...` の1行にする。`parse_command` の逆(`split_line` で区切って読み直すと元に戻る)。
    /// 空白などを含む引数は `quote_arg` で引用符に囲む。
    fn format_command(command: &Self::Command) -> String;

    /// `#[rule(status)]` を宣言したか。宣言していないルール集合では、台本の `advance` /
    /// `step until finished` は読み込みのときにエラーになる。
    const HAS_STATUS: bool = false;

    /// `#[rule(clock)]` を宣言したか。宣言していないルール集合では、台本の
    /// `step until clock T max N` は読み込みのときにエラーになる。
    const HAS_CLOCK: bool = false;

    /// 進行の状態(入力待ち・決着)。`#[rules]` のモジュールで `#[rule(status)] fn(&State) -> Status` を
    /// 宣言すると、それを呼ぶ。宣言しなければ常に `Running`。純粋関数にすること。
    ///
    /// 外周(台本の `advance`、決着の後の打ち切り、`Fuzz::stop_on_finished`、決着までのステップ数の集計)が使う。
    fn status(state: &Self::State) -> Status {
        let _ = state;
        Status::Running
    }

    /// ゲームの中の時刻(ターン数など)。`#[rule(clock)] fn(&State) -> Option<u64>` で宣言する。既定は `None`
    /// (外周のステップ数をそのまま使う)。
    ///
    /// 1コマンドで時間が進むゲーム(行動駆動。`on_step` を使わない)では外周のステップ数が 0 のまま
    /// 進まないので、ここでゲームの時刻を返すと、台本のログの見出し(`[ターン 12]`)にこちらが出る
    /// (jsonl には `clock` として足す)。台本の `@T` は外周のステップ数のまま。純粋関数にすること。
    fn clock(state: &Self::State) -> Option<u64> {
        let _ = state;
        None
    }

    /// 1ステップ進める: `ON_STEP` のルールを `order` の順に適用し、出来事をつなげて返す。
    /// ランタイム・テスト補助・状態遷移図はこれを呼ぶ。手で `ON_STEP` を回さない。
    fn step(state: Self::State) -> Outcome<Self::State, Self::Event> {
        let mut state = state;
        let mut events = Vec::new();
        for rule in Self::ON_STEP {
            let out = (rule.apply)(state);
            state = out.state;
            events.extend(out.events);
        }
        Outcome { state, events }
    }

    /// 仕込みのコマンド(`#[rule(command, staging)]`)か。
    fn is_staging(command: &Self::Command) -> bool {
        let name = Self::command_name(command);
        Self::COMMANDS
            .iter()
            .any(|spec| spec.staging && spec.name == name)
    }

    /// `format_command` の1行(`<名前> <引数>...`。引用符つき)からコマンドを読む。`format_command` の逆。
    ///
    /// # Errors
    ///
    /// 語に区切れなければ `BadLine`、空の行(コメントだけを含む)なら `EmptyLine`。
    /// ほかは [`RuleSet::parse_command`] と同じ。
    fn parse_line(line: &str) -> Result<Self::Command, ParseCommandError> {
        let words = split_line(line).map_err(ParseCommandError::BadLine)?;
        let (name, args) = words.split_first().ok_or(ParseCommandError::EmptyLine)?;
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        Self::parse_command(name, &args)
    }
}
/// 状態に持つ乱数を入れ替える、任意のトレイト。ルール集合の型 `Rules` に実装する。
///
/// ルールは乱数を状態に持つ(決定論のため)ので、状態を複製して先を試す遊び手には、
/// 乱数が次に何を出すか(敵の弾の向き・引くカード)まで見えてしまう。人には見えない未来なので、
/// 遊び手の結果が人の結果の代わりにならない。`reseed` を実装すると、先読みの補助
/// (`omochabox_runtime::testing::Lookahead::reseeded`)が、試す前に状態の乱数を遊び手の側の
/// シードに入れ替え、未来を「同じ分布から引いた、別の未来」にする。
///
/// - 入れ替えるのは、**遊び手が知りえない**乱数だけにする。乱数を系統に分けている
///   ゲーム(進行用・生成用など)で、知りえる系統(見た目用、すでに公開された生成)は残してよい
/// - 乱数から**すでに作った**見えない未来(混ぜ終えた山札の順・作り置いた次の駒など)は、乱数を入れ替えても
///   伏せられない。`reseed` の中で、それも入れ替えた乱数で作り直す(山札を混ぜ直す)。遊び手に
///   見えている情報(公開された札・盤)は作り直さない
/// - 1つのシードから複数の系統を作るときは `Rng::new(seed)` から引いた値を各系統のシードにする
/// - 純粋関数にすること(状態とシード以外に依存しない)。ルールの実行(台本・`Fuzz`・ランタイム)は
///   このトレイトを使わない。実装しても台本の期待ログは変わらない
///
/// ```ignore
/// impl omochabox::Reseed for rules::Rules {
///     fn reseed(state: &mut State, seed: u64) {
///         state.rng = omochabox::Rng::new(seed);
///     }
/// }
/// ```
pub trait Reseed: RuleSet {
    /// 状態の乱数を、`seed` から作った乱数に入れ替える。
    fn reseed(state: &mut Self::State, seed: u64);
}

/// 状態 `S`・イベント `E` の集約に対する毎ステップのルール。
pub type RuleOf<S, E> = StepRule<S, Outcome<S, E>>;

/// 戻り値の型 `Outcome`(別名でもよい)から、状態とイベントの型を取り出すための補助。
/// `#[rules]` が生成するコードが使う。利用者が直接使うものではない。
#[doc(hidden)]
pub trait OutcomeParts {
    /// 状態の型
    type State;
    /// 出来事の型
    type Event;
}

impl<S, E> OutcomeParts for Outcome<S, E> {
    type State = S;
    type Event = E;
}

/// 毎ステップ適用するルール(`#[rule(on_step, order = N)]`)。`order` の昇順に適用する。
pub struct StepRule<S, O> {
    /// ルール関数の名前
    pub name: &'static str,
    /// 適用順(昇順)
    pub order: u32,
    /// 状態を受け取り結果を返す関数
    pub apply: fn(S) -> O,
}

/// コマンドの名前と引数名(CLI・ドキュメント・テスト用)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CommandSpec {
    /// コマンドの名前(ルール関数名)
    pub name: &'static str,
    /// 引数の名前(宣言順)
    pub params: &'static [&'static str],
    /// 引数の型の表記(宣言順。`params` と同じ長さ。ソースに書いた型のまま。例: `UnitId`・`Option<u32>`)
    pub types: &'static [&'static str],
    /// 台本・テストの局面を作るための仕込みのコマンドか(`#[rule(command, staging)]`)。
    /// ふつうの遊びでは使わない。`Fuzz` の生成漏れの検査・網羅の確認の対象から外し、
    /// CLI の `--commands` では印を付けて出す。
    pub staging: bool,
}

/// 台本の引数にする列挙(`#[derive(omochabox::Arg)]` が実装する)。名前で読み書きでき、全部の値を並べられる。
///
/// 名前での読み書きは `FromStr` / `Display`(同じく derive が実装する)。遊び手やテストで
/// 全部の値を回すときは `ALL`。
pub trait Arg: Sized + 'static {
    /// 全部の値(宣言順)
    const ALL: &'static [Self];
    /// 台本で使う名前
    fn arg_name(&self) -> &'static str;
}
