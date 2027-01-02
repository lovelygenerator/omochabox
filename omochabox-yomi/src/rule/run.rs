//! 実行するときに読み込んだゲームで、台本を1本流す([`run`])。

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use omochabox::{__pick as pick, __tr as tr, Lang, RuleSet, Status};
use omochabox_runtime::{report, scenario, Format, Runtime, ValueRuntime};

use super::game::Game;
use super::rules::{show, take_text_failure, Event, Role, RuleFile, Rules, State, Text};

thread_local!(static LOADED: RefCell<Option<Rc<Game>>> = const { RefCell::new(None) });

/// 実行するときに読み込んだゲーム。[`Loaded::scope`] の間だけ使える。
pub(super) struct Loaded;

impl Loaded {
    /// `f` の間、`game` を [`Loaded`] のゲームにする(このスレッドだけ)。
    pub(super) fn scope<T>(game: &Rc<Game>, f: impl FnOnce() -> T) -> T {
        // `f` が panic しても元に戻す
        struct Restore(Option<Rc<Game>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                LOADED.set(self.0.take());
            }
        }
        let _restore = Restore(LOADED.replace(Some(game.clone())));
        f()
    }
}

impl RuleFile for Loaded {
    fn with<T>(f: impl FnOnce(&Game) -> T) -> T {
        let game = LOADED.with_borrow(Clone::clone);
        f(&game.expect("used only inside Loaded::scope"))
    }
}

/// 台本を流した結果。
#[derive(Debug)]
pub struct Run {
    /// ログ
    pub log: Result<String, Failure>,
    /// 流し終えた(または止まった)ときの状態の表示と、決着していればその結果、入力を待っていれば待っている役割。実行時エラーで止まったときは、止まる前の状態
    pub state: String,
}

/// 台本を流せなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// 台本の誤り
    Scenario(String),
    /// ルールか文言が実行時エラーになった
    Rules(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Scenario(e) | Failure::Rules(e) => f.write_str(e),
        }
    }
}

/// 台本 `source` を流し、ログを `format`(`None` なら台本の先頭の指定。なければ text)で返す。
///
/// ログの枠とステップの呼び名は [`Lang::current`] の言葉になる。
pub fn run(game: &Rc<Game>, source: &str, format: Option<Format>) -> Run {
    Loaded::scope(game, || {
        let last = Rc::new(RefCell::new(State::default()));
        let _ = take_text_failure();
        let log = log(source, format, last.clone());
        let text_failure = take_text_failure();
        let last = last.borrow();
        // ルールの誤りが先(その後の台本の誤りは、ルールが止まったせいかもしれない)
        let failure = last.stopped().map(String::from).or(text_failure);
        Run {
            log: match failure {
                Some(e) => Err(Failure::Rules(e)),
                None => log.map_err(Failure::Scenario),
            },
            state: shown(&last),
        }
    })
}

fn log(
    source: &str,
    format: Option<Format>,
    last: Rc<RefCell<State<Loaded>>>,
) -> Result<String, String> {
    let header = scenario::header(source).map_err(|e| e.to_string())?;
    if header.from.is_some() {
        return Err(tr!(
            "rules written in *.rule.yomi have no starting positions (#!from)",
            "*.rule.yomi のルールには、開始局面(#!from)がありません"
        ));
    }
    let role: Option<Role<Loaded>> = match &header.role {
        Some((line, name)) => Some(name.parse().map_err(|e| {
            tr!(
                "line {line}: cannot read the role (#!as): {e}",
                "{line}行目: 見る人(#!as)を読めません: {e}"
            )
        })?),
        None => None,
    };
    let role = role.as_ref();
    let format = format.or(header.format.map(|(_, f)| f));
    let format = format.unwrap_or(Format::Text);
    let runtime = Watched {
        inner: ValueRuntime::default(),
        last,
    };
    match Lang::current() {
        Lang::Ja => report::run_as::<Text<Loaded, true>, _>(source, runtime, format, role),
        _ => report::run_as::<Text<Loaded>, _>(source, runtime, format, role),
    }
    .map_err(|e| e.to_string())
}

/// 今の状態の表示(ログの `show` と同じ文言)。
fn shown(state: &State<Loaded>) -> String {
    let mut lines = show(state).unwrap_or_default();
    if state.stopped().is_none() {
        let status = Rules::status(state);
        match &status {
            Status::Finished { result, .. } => {
                lines.push(tr!("■ finished: {result}", "■ 終了: {result}"));
            }
            Status::AwaitingInput { .. } => {
                let roles = status.awaiting_roles().join(pick!(", ", "・"));
                lines.push(if roles.is_empty() {
                    pick!("□ waiting for input", "□ 入力待ち").to_string()
                } else {
                    tr!("□ waiting for {roles}", "□ 入力待ち: {roles}")
                });
            }
            Status::Running => {}
        }
    }
    lines.join("\n")
}

/// 最後の状態を外に残すランタイム(ログを作ると、中のランタイムは返ってこないため)。
struct Watched {
    inner: ValueRuntime<Rules<Loaded>>,
    last: Rc<RefCell<State<Loaded>>>,
}

impl Watched {
    fn keep(&self) {
        *self.last.borrow_mut() = self.state().clone();
    }
}

impl Runtime<Rules<Loaded>> for Watched {
    fn command(&mut self, command: <Rules<Loaded> as RuleSet>::Command) -> Vec<Event> {
        let events = self.inner.command(command);
        self.keep();
        events
    }

    fn step(&mut self) -> Vec<Event> {
        let events = self.inner.step();
        self.keep();
        events
    }

    fn tick(&self) -> u64 {
        self.inner.tick()
    }

    fn state(&self) -> &State<Loaded> {
        self.inner.state()
    }
}
