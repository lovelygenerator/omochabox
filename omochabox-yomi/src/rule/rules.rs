//! `*.rule.yomi` のルール集合([`Rules`])と文言([`Text`])。ほかのルール集合と同じに、台本・ログ・テストで使える。

use std::cell::RefCell;
use std::fmt;
use std::marker::PhantomData;
use std::str::FromStr;
use std::sync::Arc;

use omochabox::{
    __pick as pick, __tr as tr, quote_arg, CommandSpec, Outcome, ParseCommandError, RuleOf,
    RuleSet, Scope, Status, StepRule, Visibility,
};
use omochabox_runtime::{Narrate, NarrateAs};
use yomi_core::Value;

use super::game::Game;

/// ルールが実行時エラーで止まったときの、決着のラベル。
pub const STOPPED: &str = "rule_error";

/// どのゲームか(印の型)。[`rule_file!`](crate::rule_file) が実装する。
pub trait RuleFile: 'static {
    /// コンパイルしたゲームを `f` に渡す。毎回、同じ中身のものを渡すこと。
    fn with<T>(f: impl FnOnce(&Game) -> T) -> T;
}

/// 状態。中身は yomi の値のまま持つ。
///
/// 進行の状態と、止まった理由も一緒に持つ(ルールを純粋な関数のままにするため)。`Debug` は値の表記で、止まっていれば
/// 理由が付く。状態ハッシュ(`sync::state_hash`)もこれを使う。
pub struct State<G> {
    value: Value,
    status: Status,
    stopped: Option<Arc<str>>,
    /// 進めたステップの数(止まったときの理由に添える。比べるときは見ない)
    step: u64,
    game: PhantomData<fn() -> G>,
}

impl<G> State<G> {
    /// yomi の値(`state` で宣言した struct)。
    pub fn value(&self) -> &Value {
        &self.value
    }

    /// `state` で宣言したフィールドを読む。
    pub fn field(&self, name: &str) -> Option<&Value> {
        match &self.value {
            Value::Struct(s) => s.get(name),
            _ => None,
        }
    }

    /// ルールが実行時エラーで止まっていれば、その理由。
    pub fn stopped(&self) -> Option<&str> {
        self.stopped.as_deref()
    }

    /// 止まったことにする。
    fn stop(&mut self, what: &str, reason: &str) -> Event {
        let reason: Arc<str> = stop_text(what, self.step, reason).into();
        self.stopped = Some(reason.clone());
        self.status = Status::finished(STOPPED);
        Event::Stopped(reason)
    }
}

/// 止まった理由の文。
pub(super) fn stop_text(what: &str, step: u64, reason: &str) -> String {
    tr!(
        "the rules stopped in {what} (after {step} steps): {reason}",
        "ルールの {what} で止まりました({step} ステップ進めた後): {reason}"
    )
}

impl<G> Clone for State<G> {
    fn clone(&self) -> Self {
        State {
            value: self.value.clone(),
            status: self.status.clone(),
            stopped: self.stopped.clone(),
            step: self.step,
            game: PhantomData,
        }
    }
}

impl<G> PartialEq for State<G> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.stopped == other.stopped
    }
}

impl<G> fmt::Debug for State<G> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value.to_repl_text())?;
        match &self.stopped {
            Some(reason) => write!(f, " ({reason})"),
            None => Ok(()),
        }
    }
}

impl<G: RuleFile> Default for State<G> {
    fn default() -> Self {
        let (value, status) = G::with(|game| game.first.clone());
        State {
            value,
            status,
            stopped: None,
            step: 0,
            game: PhantomData,
        }
    }
}

/// 出来事。
#[derive(Clone, PartialEq)]
pub enum Event {
    /// `emit` した値(`event` で宣言したもの)
    Emitted(Value),
    /// ルールが実行時エラーで止まった。中身は理由
    Stopped(Arc<str>),
}

impl Event {
    /// `event` で宣言した名前。止まったときは `None`。
    pub fn name(&self) -> Option<&str> {
        match self {
            Event::Emitted(Value::Enum(e)) => Some(e.variant()),
            _ => None,
        }
    }
}

impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Event::Emitted(value) => f.write_str(&value.to_repl_text()),
            Event::Stopped(reason) => write!(f, "Stopped({reason:?})"),
        }
    }
}

/// コマンド。台本の1行から `Rules::<G>::parse_line("light 3")` で作る。
#[derive(Clone)]
pub struct Command {
    /// 宣言の何番目か
    pub(super) index: usize,
    pub(super) name: &'static str,
    pub(super) args: Vec<Value>,
    /// 台本に書かれた引数
    pub(super) words: Vec<String>,
}

impl Command {
    /// 引数の値。
    pub fn args(&self) -> &[Value] {
        &self.args
    }

    fn line(&self) -> String {
        let words = self.words.iter().map(|w| quote_arg(w).to_string());
        std::iter::once(self.name.to_string())
            .chain(words)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// 台本の1行と同じ表記。
impl fmt::Debug for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.line())
    }
}

/// `G` のファイルに書かれたルール集合。
///
/// コマンドの一覧は実行するまで決まらないので、`COMMANDS` は空で、`ON_STEP` は全部をまとめた1つ。宣言の一覧は
/// [`Game::describe`]・[`Game::describe_json`] で読む。
pub struct Rules<G>(PhantomData<fn() -> G>);

impl<G: RuleFile> Rules<G> {
    fn apply(
        game: &Game,
        mut state: State<G>,
        (kind, name, call): (&str, &str, &str),
        args: Vec<Value>,
        events: &mut Vec<Event>,
    ) -> State<G> {
        if state.stopped.is_some() {
            return state;
        }
        let mut all = vec![state.value.clone()];
        all.extend(args);
        match game.read::<(Value, Vec<Value>)>(call, all) {
            Ok((value, emitted)) => {
                state.value = value;
                events.extend(emitted.into_iter().map(Event::Emitted));
                match game.status(&state.value) {
                    Ok(status) => state.status = status,
                    Err(e) => events.push(state.stop("finish", &e)),
                }
            }
            Err(e) => events.push(state.stop(&format!("{kind} {name}"), &e)),
        }
        state
    }

    /// 毎ステップのルールを、書いた順に全部適用する。
    fn step_all(mut state: State<G>) -> Outcome<State<G>, Event> {
        let mut events = Vec::new();
        state = G::with(|game| {
            for step in &game.steps {
                // 入力を待つ間と、決着した後は動かさない。前のルールでそうなることがあるので、ルールごとに調べる
                if !matches!(state.status, Status::Running) {
                    break;
                }
                let at = ("step", step.name.as_str(), step.call.as_str());
                state = Self::apply(game, state, at, Vec::new(), &mut events);
            }
            state
        });
        state.step += 1;
        Outcome { state, events }
    }
}

impl<G: RuleFile> RuleSet for Rules<G> {
    type State = State<G>;
    type Event = Event;
    type Command = Command;
    type Diag = ();
    const COMMANDS: &'static [CommandSpec] = &[];
    const ON_STEP: &'static [RuleOf<State<G>, Event>] = &[StepRule {
        name: "step",
        order: 1,
        apply: Self::step_all,
    }];
    const HAS_STATUS: bool = true;

    fn handle(state: State<G>, command: Command) -> Outcome<State<G>, Event> {
        let mut events = Vec::new();
        let state = G::with(|game| {
            let declared = &game.commands[command.index];
            let at = ("command", declared.name, declared.call.as_str());
            Self::apply(game, state, at, command.args, &mut events)
        });
        Outcome { state, events }
    }

    fn command_name(command: &Command) -> &'static str {
        command.name
    }

    fn parse_command(name: &str, args: &[&str]) -> Result<Command, ParseCommandError> {
        G::with(|game| game.parse(name, args))
    }

    fn format_command(command: &Command) -> String {
        command.line()
    }

    fn status(state: &State<G>) -> Status {
        state.status.clone()
    }
}

/// `role` で宣言した役割。表記は台本での名前(`P1` なら `p1`)。
pub struct Role<G> {
    name: &'static str,
    game: PhantomData<fn() -> G>,
}

impl<G> Role<G> {
    fn new(name: &'static str) -> Self {
        Role {
            name,
            game: PhantomData,
        }
    }

    /// 台本での名前。
    pub fn name(&self) -> &'static str {
        self.name
    }
}

impl<G> Clone for Role<G> {
    fn clone(&self) -> Self {
        Role::new(self.name)
    }
}

impl<G> PartialEq for Role<G> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl<G> fmt::Debug for Role<G> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

impl<G> fmt::Display for Role<G> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

impl<G: RuleFile> FromStr for Role<G> {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        G::with(|game| {
            if let Some(name) = game.roles.iter().find(|name| **name == text) {
                return Ok(Role::new(name));
            }
            Err(if game.roles.is_empty() {
                tr!(
                    "these rules declare no roles (write role P1, P2)",
                    "このルールには役割の宣言がありません(role P1, P2 の形で書く)"
                )
            } else {
                tr!(
                    "there is no role `{text}` (write one of {})",
                    "役割「{text}」はありません({} のどれかを書いてください)",
                    game.roles.join(pick!(", ", "・"))
                )
            })
        })
    }
}

/// 役割ごとに情報を隠す書き方はまだないので、どの役割にも、出来事とコマンドが全部見える。
impl<G: RuleFile> Visibility for Rules<G> {
    type Role = Role<G>;

    fn roles(_: &State<G>) -> Vec<Role<G>> {
        G::with(|game| game.roles.iter().map(|name| Role::new(name)).collect())
    }

    fn event_scope(_: &Event) -> Scope<Role<G>, Event> {
        Scope::All
    }
}

thread_local! {
    /// 文言・表示の `fn` が最初に止まった理由([`take_text_failure`] で取り出す)
    static TEXT_FAILURE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// このスレッドで、文言か表示が止まっていれば、その理由を取り出す。
pub(super) fn take_text_failure() -> Option<String> {
    TEXT_FAILURE.take()
}

/// 止まった理由を残し、代わりの文として返す。
fn note(reason: String) -> String {
    TEXT_FAILURE.with_borrow_mut(|first| {
        first.get_or_insert_with(|| reason.clone());
    });
    reason
}

/// 出来事の文言。
pub(super) fn say<G: RuleFile>(event: &Event, state: &State<G>) -> Result<String, String> {
    match event {
        Event::Emitted(value) => G::with(|game| game.say(value)).map_err(|e| {
            let what = tr!("the wording of event", "event の文言");
            stop_text(&what, state.step, &e)
        }),
        Event::Stopped(reason) => Ok(reason.to_string()),
    }
}

/// 状態の表示。
pub(super) fn show<G: RuleFile>(state: &State<G>) -> Result<Vec<String>, String> {
    G::with(|game| game.show(&state.value)).map_err(|e| stop_text("show", state.step, &e))
}

/// `G` のファイルに書かれた文言(`event` と `show`)。`JA` なら、ログの見出しのステップの呼び名を日本語にする。
///
/// 文言が実行時エラーになると、代わりに理由を出す([`run`](super::run()) は `Err` にする)。
pub struct Text<G, const JA: bool = false>(PhantomData<fn() -> G>);

impl<G: RuleFile, const JA: bool> Narrate for Text<G, JA> {
    type Rules = Rules<G>;
    const STEP: &'static str = if JA { "ステップ" } else { "step" };

    fn event(event: &Event) -> String {
        Self::event_in(event, &State::default())
    }

    fn event_in(event: &Event, state: &State<G>) -> String {
        say(event, state).unwrap_or_else(note)
    }

    fn state(state: &State<G>) -> Vec<String> {
        show(state).unwrap_or_else(|e| vec![note(e)])
    }
}

/// どの役割にも、状態の表示は全部見える([`Visibility`] の実装と同じ)。
impl<G: RuleFile, const JA: bool> NarrateAs for Text<G, JA> {
    fn state_as(state: &State<G>, _: &Role<G>) -> Vec<String> {
        Self::state(state)
    }
}
