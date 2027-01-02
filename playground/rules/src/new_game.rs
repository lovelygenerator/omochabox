//! 「新しく作る」: コマンド・状態・イベント・文言を、ページの欄だけで宣言するゲーム。
//!
//! 欄の中身は yomi の方言 `rule`(変換は `new_game/rule.yomi`)で、変換がふつうの yomi にする。コマンドの一覧は
//! 動かすまで分からないので、`#[rules]` は使わず、yomi の値をそのまま持つルール集合([`NewRules`])を手で実装する。
//! 台本の読み取りとログは、ほかのゲームと同じ `omochabox-runtime` のもの。

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use omochabox::{quote_arg, CommandSpec, Outcome, ParseCommandError, RuleOf, RuleSet, Status};
use omochabox_runtime::{report, scenario, Narrate, ValueRuntime};
use yomi_core::tools::dialect::{lower_dialect, Dialect};
use yomi_core::{
    compile, CompileOptions, Diagnostic, EnumValue, FromValue, IntoValue, Program, Registry,
    RegistryError, Source, Ty, TypeKind, Value, Vm, VmConfig,
};

use crate::io::{self, english, tr};
use crate::script::{messages, place};

/// 変換のモジュールと、欄の中身のモジュール。
const DIALECT: &str = "rule";
const MODULE: &str = "game";

/// 実行した結果。
#[derive(Debug)]
pub struct NewReport {
    /// ルール集合の説明(`Entry::describe_json` と同じ形の JSON。引数に `options` を足す)。コンパイルできなければ空
    pub info: String,
    /// 方言を変換した後の yomi。変換できなければ空
    pub core: String,
    /// 台本を流し終えた(または止まった)ときの状態の表示と、決着していればその結果。コンパイルできなければ空
    pub state: String,
    /// ログ。コンパイルできない・実行時エラーになった・台本が誤っているときは、その理由
    pub log: Result<String, String>,
}

/// 方言 `rule` で書いたルール `rules` で、台本 `source` を実行する。`format` は、空なら台本の先頭の指定に従う。
pub fn run_new(format: &str, rules: &str, source: &str) -> NewReport {
    let mut report = NewReport {
        info: String::new(),
        core: String::new(),
        state: String::new(),
        log: Ok(String::new()),
    };
    report.log = run(format, rules, source, &mut report);
    report
}

fn run(format: &str, rules: &str, source: &str, out: &mut NewReport) -> Result<String, String> {
    let registry = registry().map_err(|e| format!("{e:?}"))?;
    let sources = [
        Source::core(DIALECT, include_str!("new_game/rule.yomi")),
        Source::dialect(MODULE, DIALECT, rules),
    ];
    let options = CompileOptions::default().dialect(DIALECT, DIALECT);
    if let Ok(Some(lowered)) = lower_dialect(&sources, &registry, &options, MODULE) {
        if !lowered.core.is_empty() {
            out.core = lowered.core;
        }
    }
    let (program, _warnings) = compile(&sources, &registry, &options).map_err(|e| lines(&e))?;
    let game = Rc::new(Game::new(program, registry)?);
    out.info = game.info();
    let format = io::format(format, source)?;
    let header = scenario::header(source).map_err(|e| e.to_string())?;
    if header.role.is_some() || header.from.is_some() {
        return Err(tr!(
            "「新しく作る」のルールには、役割(#!as)も開始局面(#!from)もありません",
            "the rules of a new game have no roles (#!as) and no starting positions (#!from)"
        ));
    }
    let first = game.call("__init", Vec::new())?;
    *game.last.borrow_mut() = first.clone();
    CURRENT.set(Some(game.clone()));
    let runtime = ValueRuntime::<NewRules>::from_state(Plain(first));
    let log = if english() {
        report::run::<NewText<true>, _>(source, runtime, format)
    } else {
        report::run::<NewText<false>, _>(source, runtime, format)
    }
    .map_err(|e| e.to_string());
    out.state = game.shown();
    CURRENT.set(None);
    // ルールの誤りが先(その後の台本の誤りは、ルールが止まったせいかもしれない)
    match game.failure.take() {
        Some(e) => Err(e),
        None => log,
    }
}

fn registry() -> Result<Registry, RegistryError> {
    let mut registry = Registry::new();
    registry.package::<Dialect>()?;
    registry.package::<yomi_std::rand::Rand>()?;
    Ok(registry)
}

/// 欄の中の誤りを1行に1つ(行と列つき)。
fn lines(all: &[Diagnostic]) -> String {
    let m = messages();
    let text = |d: &Diagnostic| {
        let line = m.diagnostic_line(&place(), d);
        let line = line
            .replace("（方言 'rule'）", "")
            .replace(" (dialect 'rule')", "");
        // 方言の誤りの文は「日本語␟英語」(rule.yomi)。位置は日本語の前にある
        match line.split_once('␟') {
            Some((ja, _)) if !english() => ja.to_string(),
            Some((head, en)) => {
                let place = head.split_inclusive("error: ").next().unwrap_or_default();
                format!("{place}{en}")
            }
            None => line,
        }
    };
    all.iter()
        .filter(|d| d.module != DIALECT && d.severity == yomi_core::Severity::Error)
        .map(text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// 宣言されたコマンド。
struct Declared {
    /// 台本での名前(`RuleSet` が `'static` を求めるので、[`intern`] で使い回す。引数の名前も同じ)
    name: &'static str,
    params: Vec<Param>,
}

struct Param {
    name: &'static str,
    /// 書かれたままの型
    text: String,
    kind: Kind,
}

/// 台本に書ける引数の型。
enum Kind {
    Int,
    Bool,
    Str,
    /// 引数のない列挙。型の名前と、台本での名前・列挙子
    Enum(String, Vec<(String, String)>),
}

/// コンパイルしたゲーム。
struct Game {
    vm: RefCell<Vm<'static>>,
    commands: Vec<Declared>,
    steps: Vec<String>,
    /// 最初に起きた実行時エラー。起きたら、それからはルールを動かさない
    failure: RefCell<Option<String>>,
    /// 最後にルールを適用した後の状態
    last: RefCell<Value>,
    /// 進めたステップの数(止まったときの理由に添える)
    step: Cell<u64>,
}

impl Game {
    fn new(program: Program, registry: Registry) -> Result<Self, String> {
        let program = Arc::new(program);
        let vm = Vm::new_shared(
            program.clone(),
            Arc::new(registry),
            VmConfig::default().start(""),
        )
        .map_err(|e| messages().vm_error(&e))?;
        let mut game = Game {
            vm: RefCell::new(vm),
            commands: Vec::new(),
            steps: Vec::new(),
            failure: RefCell::new(None),
            last: RefCell::new(Value::Unit),
            step: Cell::new(0),
        };
        game.steps = game.read("__steps", Vec::new())?;
        for (name, params) in
            game.read::<Vec<(String, Vec<(String, String)>)>>("__commands", Vec::new())?
        {
            let entry = program
                .fn_entry(&format!("{MODULE}::__call_{name}"))
                .ok_or_else(|| {
                    tr!(
                        "コマンドの fn がありません",
                        "the fn of a command is missing"
                    )
                })?;
            // 1つ目は状態
            let params = params
                .into_iter()
                .zip(&entry.params()[1..])
                .map(|((param, text), ty)| {
                    let kind = Kind::of(ty, &program).ok_or_else(|| {
                        tr!(
                            "コマンド {name} の引数 {param} の型 {text} は、台本に書けません(int・bool・str か、値を持たない enum にしてください)",
                            "the type {text} of the argument {param} of the command {name} cannot be written in a script (use int, bool, str or an enum without values)"
                        )
                    })?;
                    Ok(Param { name: intern(&param), text, kind })
                })
                .collect::<Result<_, String>>()?;
            game.commands.push(Declared {
                name: intern(&name),
                params,
            });
        }
        Ok(game)
    }

    fn call(&self, name: &str, args: Vec<Value>) -> Result<Value, String> {
        self.vm
            .borrow_mut()
            .call_fn(&format!("{MODULE}::{name}"), args)
            .map_err(|e| messages().vm_error(&e))
    }

    fn read<T: FromValue>(&self, name: &str, args: Vec<Value>) -> Result<T, String> {
        T::from_value(&self.call(name, args)?).ok_or_else(|| {
            tr!(
                "{name} の値の形が違います",
                "the value of {name} has the wrong shape"
            )
        })
    }

    /// 表示や決着の `fn` を呼ぶ。止まったら理由を残し、`T` の既定値を返す。
    fn ask<T: FromValue + Default>(&self, what: &str, name: &str, arg: &Value) -> T {
        if self.failure.borrow().is_some() {
            return T::default();
        }
        self.read(name, vec![arg.clone()]).unwrap_or_else(|e| {
            self.fail(what, &e);
            T::default()
        })
    }

    /// 今の状態の表示(ログと同じ `show` の文言)。実行時エラーの後でも、止まる前の状態を出す。
    fn shown(&self) -> String {
        let last = vec![self.last.borrow().clone()];
        let mut lines: Vec<String> = self.read("__show", last.clone()).unwrap_or_default();
        if let Ok(Some(result)) = self.read::<Option<String>>("__status", last) {
            lines.push(tr!("■ 終了: {result}", "■ finished: {result}"));
        }
        lines.join("\n")
    }

    fn fail(&self, what: &str, reason: &str) {
        self.failure.borrow_mut().get_or_insert(tr!(
            "ルールの {what} で止まりました({} ステップ進めた後): {reason}",
            "the rules stopped in {what} (after {} steps): {reason}",
            self.step.get()
        ));
    }

    /// command か step を1つ適用する。止まったら、状態を変えずに理由を残す。
    fn apply(&self, what: &str, name: &str, state: Plain, args: &[Value]) -> Outcome<Plain, Plain> {
        let mut out = Outcome {
            state,
            events: Vec::new(),
        };
        if self.failure.borrow().is_some() {
            return out;
        }
        let mut all = vec![out.state.0.clone()];
        all.extend_from_slice(args);
        match self.read::<(Value, Vec<Value>)>(&format!("__call_{name}"), all) {
            Ok((state, events)) => {
                *self.last.borrow_mut() = state.clone();
                out.state = Plain(state);
                out.events = events.into_iter().map(Plain).collect();
            }
            Err(e) => self.fail(&format!("{what} {name}"), &e),
        }
        out
    }

    /// `omochabox_runtime::Entry::describe_json` と同じ形の説明。
    fn info(&self) -> String {
        let list = |items: Vec<String>| format!("[{}]", items.join(","));
        let commands = self.commands.iter().map(|c| {
            let params = c.params.iter().map(|p| {
                // 選ぶ引数は、ページがボタンにするための一覧(`options`)も出す
                let options: Vec<&str> = match &p.kind {
                    Kind::Enum(_, all) => all.iter().map(|(n, _)| n.as_str()).collect(),
                    Kind::Bool => vec!["true", "false"],
                    _ => Vec::new(),
                };
                let ty = match &p.kind {
                    Kind::Enum(..) => options.join(" | "),
                    _ => p.text.clone(),
                };
                format!(
                    "{{\"name\":{},\"type\":{},\"options\":{}}}",
                    json(p.name),
                    json(&ty),
                    list(options.iter().map(|o| json(o)).collect())
                )
            });
            format!(
                "{{\"name\":{},\"params\":{},\"staging\":false}}",
                json(c.name),
                list(params.collect())
            )
        });
        let steps = self.steps.iter().enumerate();
        let steps = steps.map(|(i, n)| format!("{{\"name\":{},\"order\":{i}}}", json(n)));
        format!(
            "{{\"name\":\"new\",\"step\":{},\"commands\":{},\"on_step\":{},\"status\":true,\"clock\":false,\"roles\":null,\"starts\":[]}}",
            json(if english() { NewText::<true>::STEP } else { NewText::<false>::STEP }),
            list(commands.collect()),
            list(steps.collect())
        )
    }
}

/// JSON の文字列(名前と型だけに使う。制御文字は出てこない)。
fn json(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// 名前を `'static` にする。同じ名前は使い回すので、欄を書き換え続けても増え続けない。
fn intern(name: &str) -> &'static str {
    thread_local!(static NAMES: RefCell<BTreeSet<&'static str>> = const { RefCell::new(BTreeSet::new()) });
    NAMES.with_borrow_mut(|all| match all.get(name) {
        Some(known) => known,
        None => {
            let new: &'static str = Box::leak(name.into());
            all.insert(new);
            new
        }
    })
}

/// 列挙子の台本での名前(`#[derive(omochabox::Arg)]` と同じ snake_case)。
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

impl Kind {
    fn of(ty: &Ty, program: &Program) -> Option<Kind> {
        Some(match ty {
            Ty::Int => Kind::Int,
            Ty::Bool => Kind::Bool,
            Ty::Str => Kind::Str,
            Ty::Enum(name, _) => {
                let decl = program.types().iter().find(|d| d.name() == &**name)?;
                let TypeKind::Enum { variants } = decl.kind() else {
                    return None;
                };
                if variants.iter().any(|v| !v.args().is_empty()) {
                    return None;
                }
                let names = variants
                    .iter()
                    .map(|v| (snake(v.name()), v.name().to_string()));
                Kind::Enum(name.to_string(), names.collect())
            }
            _ => return None,
        })
    }

    fn parse(&self, text: &str) -> Result<Value, String> {
        Ok(match self {
            Kind::Int => text
                .parse::<i64>()
                .map_err(|_| tr!("整数を書いてください", "write an integer"))?
                .into_value(),
            Kind::Bool => match text {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                _ => return Err(tr!("true か false を書いてください", "write true or false")),
            },
            Kind::Str => text.to_string().into_value(),
            Kind::Enum(ty, all) => {
                let Some((_, variant)) = all.iter().find(|(n, _)| n == text) else {
                    let names: Vec<_> = all.iter().map(|(n, _)| n.as_str()).collect();
                    return Err(tr!(
                        "{} のどれかを書いてください",
                        "write one of {}",
                        names.join(if english() { ", " } else { "・" })
                    ));
                };
                Value::Enum(EnumValue::new(ty.as_str(), variant.as_str(), Vec::new()).into())
            }
        })
    }
}

thread_local!(static CURRENT: RefCell<Option<Rc<Game>>> = const { RefCell::new(None) });

/// 今動かしているゲーム(`RuleSet` の関数は自分の値を持たないので、ここから引く)。
fn current() -> Rc<Game> {
    CURRENT
        .with_borrow(Clone::clone)
        .expect("run の中でだけ呼ぶ")
}

/// yomi の値(状態・イベント)。`Debug` は yomi の書き方(jsonl の `value` に出る)。
#[derive(Clone)]
struct Plain(Value);

impl fmt::Debug for Plain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.to_repl_text())
    }
}

/// 台本の1行から読んだコマンド。
#[derive(Clone, Debug)]
struct NewCommand {
    name: &'static str,
    /// 台本に書かれた引数
    words: Vec<String>,
    args: Vec<Value>,
}

/// 動かすまで中身の決まらないルール集合。コマンドは [`current`] のゲームの宣言から読む。
struct NewRules;

impl RuleSet for NewRules {
    type State = Plain;
    type Event = Plain;
    type Command = NewCommand;
    type Diag = ();
    // 一覧はコンパイルした後に決まる(`Game::info`)
    const COMMANDS: &'static [CommandSpec] = &[];
    const ON_STEP: &'static [RuleOf<Plain, Plain>] = &[];
    const HAS_STATUS: bool = true;

    fn handle(state: Plain, command: NewCommand) -> Outcome<Plain, Plain> {
        current().apply("command", command.name, state, &command.args)
    }

    fn step(mut state: Plain) -> Outcome<Plain, Plain> {
        let game = current();
        let mut events = Vec::new();
        for name in &game.steps {
            // 決着した後は動かさない。前のルールで決着することがあるので、ルールごとに調べる
            if !matches!(Self::status(&state), Status::Running) {
                break;
            }
            let out = game.apply("step", name, state, &[]);
            state = out.state;
            events.extend(out.events);
        }
        game.step.set(game.step.get() + 1);
        Outcome { state, events }
    }

    fn command_name(command: &NewCommand) -> &'static str {
        command.name
    }

    fn parse_command(name: &str, args: &[&str]) -> Result<NewCommand, ParseCommandError> {
        let game = current();
        let declared = game
            .commands
            .iter()
            .find(|c| c.name == name)
            .ok_or_else(|| ParseCommandError::UnknownCommand(name.to_string()))?;
        if declared.params.len() != args.len() {
            return Err(ParseCommandError::WrongArgCount {
                command: declared.name,
                expected: declared.params.len(),
                got: args.len(),
            });
        }
        let values = declared.params.iter().zip(args).map(|(p, text)| {
            p.kind
                .parse(text)
                .map_err(|reason| ParseCommandError::BadArg {
                    command: declared.name,
                    param: p.name,
                    value: text.to_string(),
                    reason,
                })
        });
        Ok(NewCommand {
            name: declared.name,
            words: args.iter().map(ToString::to_string).collect(),
            args: values.collect::<Result<_, _>>()?,
        })
    }

    fn format_command(command: &NewCommand) -> String {
        let words = command.words.iter().map(|w| quote_arg(w).to_string());
        std::iter::once(command.name.to_string())
            .chain(words)
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn status(state: &Plain) -> Status {
        match current().ask::<Option<String>>("finish", "__status", &state.0) {
            Some(result) => Status::finished(result),
            None => Status::Running,
        }
    }
}

/// 「新しく作る」の文言。`EN` なら、ログの見出しの呼び名を英語にする。
struct NewText<const EN: bool>;

impl<const EN: bool> Narrate for NewText<EN> {
    type Rules = NewRules;
    const STEP: &'static str = if EN { "step" } else { "ステップ" };

    fn event(event: &Plain) -> String {
        current()
            .ask::<Option<String>>(
                &tr!("event の文言", "the wording of event"),
                "__say",
                &event.0,
            )
            .unwrap_or_else(|| format!("{event:?}").replacen("Event::", "", 1))
    }

    fn state(state: &Plain) -> Vec<String> {
        current().ask("show", "__show", &state.0)
    }
}
