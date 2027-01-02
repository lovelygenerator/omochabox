//! yomi の `fn` をルールとして動かすランタイム。
//!
//! 状態の正本は yomi の値で持ち、操作のたびに見本の状態の型へ写す。見本の文言・画面は写したものだけを見る。

use std::rc::Rc;

use omochabox::RuleSet;
use omochabox_runtime::Runtime;
use omochabox_yomi::yomi_core::{FromValue, Registry, RegistryError, Source, Value};
use omochabox_yomi::{Error, Script};
use yomi_core::messages::{Lang, Messages};

use crate::io::{english, tr};

/// yomi で書き換えられるゲーム。見本のルール集合と、yomi の `fn`・値との対応。
pub trait Game: 'static {
    /// 見本のルール集合
    type Rules: RuleSet<State: Default>;
    /// yomi のモジュールの名前(`fn` は `<MODULE>::<名前>` で呼ぶ)
    const MODULE: &'static str;
    /// 毎ステップ呼ぶ `fn`(この順)
    const STEPS: &'static [&'static str];

    /// 受け渡す型を登録する。
    fn register(registry: &mut Registry) -> Result<(), RegistryError>;
    /// コマンドに当たる `fn` の名前と引数。
    fn command(command: &CommandOf<Self>) -> (&'static str, Vec<Value>);
    /// 毎ステップの `fn` を呼ぶ状態か(見本の `step_when`)。
    fn running(state: &StateOf<Self>) -> bool;
    /// 見本の状態に写す。写せなければ、その理由。
    fn state(value: &Value) -> Result<StateOf<Self>, String>;
    /// 見本のイベントに写す。写せなければ、その理由。
    fn event(value: &Value) -> Result<EventOf<Self>, String>;
    /// 誤りではないが、知らせたいこと。
    fn note(_rules: &str) -> Option<String> {
        None
    }
}

type StateOf<G> = <<G as Game>::Rules as RuleSet>::State;
type EventOf<G> = <<G as Game>::Rules as RuleSet>::Event;
type CommandOf<G> = <<G as Game>::Rules as RuleSet>::Command;

pub(crate) fn messages() -> Messages {
    Messages::new(if english() { Lang::En } else { Lang::Ja })
}

/// 誤りの位置の前に付ける、欄の名前。ページ(`main.js`)もこの形で行を読む。
pub(crate) fn place() -> String {
    tr!("ルール", "Rules")
}

/// yomi のソースをコンパイルする。
///
/// # Errors
/// コンパイルできないとき、誤りの一覧(1行に1つ。行と列つき)。
pub fn compile<G: Game>(rules: &str) -> Result<Script, String> {
    let mut registry = Registry::new();
    G::register(&mut registry).map_err(|e| format!("{e:?}"))?;
    Script::new(&[Source::core(G::MODULE, rules)], registry).map_err(|e| match e {
        Error::Compile(all) => {
            let m = messages();
            let line = |d| m.diagnostic_line(&place(), d);
            all.iter().map(line).collect::<Vec<_>>().join("\n")
        }
        Error::Vm(e) => messages().vm_error(&e),
        e => e.to_string(),
    })
}

/// 整数を見本の型に直す。入らなければ、何がいくつだったかを返す。
pub(crate) fn number<T: TryFrom<i64>>(what: &str, value: i64) -> Result<T, String> {
    T::try_from(value).map_err(|_| {
        tr!(
            "{what} が {value} になりました(扱えない値です)",
            "{what} became {value}, which is out of range"
        )
    })
}

/// yomi の `fn` をルールとして動かすランタイム。
///
/// `fn` が実行時エラーになるか、見本の型に写せない値を返すと、理由を `on_error` に渡し、それからは何も起きなくなる。
pub struct ScriptRuntime<G: Game> {
    script: Rc<Script>,
    value: Value,
    state: StateOf<G>,
    tick: u64,
    stopped: bool,
    on_error: Box<dyn Fn(String)>,
}

impl<G: Game> ScriptRuntime<G> {
    /// `fn init()` の状態から始める。
    pub fn new(script: Rc<Script>, on_error: impl Fn(String) + 'static) -> Self {
        let mut runtime = ScriptRuntime {
            script,
            value: Value::Unit,
            state: StateOf::<G>::default(),
            tick: 0,
            stopped: false,
            on_error: Box::new(on_error),
        };
        let first = runtime
            .call("init", Vec::new())
            .and_then(|value| Ok((G::state(&value)?, value)));
        match first {
            Ok((state, value)) => (runtime.state, runtime.value) = (state, value),
            Err(e) => runtime.stop("init", &e),
        }
        runtime
    }

    fn call(&self, name: &str, args: Vec<Value>) -> Result<Value, String> {
        self.script
            .call(&format!("{}::{name}", G::MODULE), args)
            .map_err(|e| messages().vm_error(&e))
    }

    fn stop(&mut self, name: &str, reason: &str) {
        self.stopped = true;
        (self.on_error)(tr!(
            "ルールの fn {name} で止まりました({} ステップ進めた後): {reason}",
            "the rules stopped in fn {name} (after {} steps): {reason}",
            self.tick
        ));
    }

    /// ルールを1つ適用し、起きたことを `events` に足す。
    fn apply(&mut self, name: &str, args: Vec<Value>, events: &mut Vec<EventOf<G>>) {
        if self.stopped {
            return;
        }
        let mut all = vec![self.value.clone()];
        all.extend(args);
        let result = self.call(name, all).and_then(|value| {
            let (value, happened) = <(Value, Vec<Value>)>::from_value(&value).ok_or_else(|| {
                tr!(
                    "(状態, list<イベント>) を返してください",
                    "return (state, list<event>)"
                )
            })?;
            let state = G::state(&value)?;
            let happened = happened
                .iter()
                .map(G::event)
                .collect::<Result<Vec<_>, _>>()?;
            Ok((value, state, happened))
        });
        match result {
            Ok((value, state, happened)) => {
                self.value = value;
                self.state = state;
                events.extend(happened);
            }
            Err(e) => self.stop(name, &e),
        }
    }
}

impl<G: Game> Runtime<G::Rules> for ScriptRuntime<G> {
    fn command(&mut self, command: CommandOf<G>) -> Vec<EventOf<G>> {
        let (name, args) = G::command(&command);
        let mut events = Vec::new();
        self.apply(name, args, &mut events);
        events
    }

    fn step(&mut self) -> Vec<EventOf<G>> {
        let mut events = Vec::new();
        for name in G::STEPS {
            // 前のルールで決着することがあるので、ルールごとに調べる(`#[rule(step_when)]` と同じ)
            if G::running(&self.state) {
                self.apply(name, Vec::new(), &mut events);
            }
        }
        self.tick += 1;
        events
    }

    fn tick(&self) -> u64 {
        self.tick
    }

    fn state(&self) -> &StateOf<G> {
        &self.state
    }
}
