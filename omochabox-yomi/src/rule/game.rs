//! コンパイルした `*.rule.yomi`([`Game`])と、宣言されたコマンドの一覧・説明。

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use omochabox::{__pick as pick, __tr as tr, ParseCommandError, Status};
use yomi_core::tools::dialect::{lower_dialect, Dialect};
use yomi_core::{
    CompileOptions, Diagnostic, EnumValue, FromValue, IntoValue, Program, Registry, RegistryError,
    Severity, Source, Ty, TypeKind, Value,
};

use super::rules::{stop_text, Command};
use crate::{messages, Error, Script};

/// 変換のモジュール(方言の名前も同じ)と、ゲームのモジュール。
const DIALECT: &str = "rule";
const MODULE: &str = "game";

/// 変換が作る `fn`(`rule.yomi` の先頭を参照)。
const INIT: &str = "game::__init";
const STATUS: &str = "game::__status";
const SAY: &str = "game::__say";
const SHOW: &str = "game::__show";

/// コンパイルした `*.rule.yomi`。
#[derive(Debug)]
pub struct Game {
    script: Script,
    warnings: Vec<String>,
    pub(super) commands: Vec<Declared>,
    pub(super) steps: Vec<Step>,
    /// `role` で宣言した役割の、台本での名前(宣言した順)
    pub(super) roles: Vec<&'static str>,
    /// 始めの状態と、その進行の状態
    pub(super) first: (Value, Status),
}

/// 宣言されたコマンド。
#[derive(Debug)]
pub(super) struct Declared {
    /// 台本での名前(`RuleSet` が `'static` を求めるので、[`intern`] で使い回す。引数の名前も同じ)
    pub(super) name: &'static str,
    /// 呼ぶ `fn`
    pub(super) call: String,
    pub(super) params: Vec<Param>,
}

/// 毎ステップのルール。
#[derive(Debug)]
pub(super) struct Step {
    pub(super) name: String,
    /// 呼ぶ `fn`
    pub(super) call: String,
}

#[derive(Debug)]
pub(super) struct Param {
    name: &'static str,
    /// 書かれたままの型
    text: String,
    pub(super) kind: Kind,
}

/// 台本に書ける引数の型。
#[derive(Debug)]
pub(super) enum Kind {
    Int,
    Bool,
    Str,
    /// 引数のない列挙。型の名前と、台本での名前・列挙子
    Enum(String, Vec<(String, String)>),
}

fn sources(rules: &str) -> [Source<'_>; 2] {
    // BOM はコア言語では読み飛ばされるが、方言の変換には渡ってしまう(yomi 0.5.2)
    let rules = rules.strip_prefix('\u{feff}').unwrap_or(rules);
    [
        Source::core(DIALECT, include_str!("rule.yomi")),
        Source::dialect(MODULE, DIALECT, rules),
    ]
}

fn options() -> CompileOptions {
    CompileOptions::default().dialect(DIALECT, DIALECT)
}

fn registry() -> Result<Registry, RegistryError> {
    let mut registry = Registry::new();
    registry.package::<Dialect>()?;
    Ok(registry)
}

/// 方言を変換した後の yomi。変換できなければ `None`(誤りの一覧は [`Game::compile`] が返す)。
pub fn lower(rules: &str) -> Option<String> {
    let mut registry = registry().ok()?;
    registry.package::<yomi_std::rand::Rand>().ok()?;
    let lowered = lower_dialect(&sources(rules), &registry, &options(), MODULE).ok()??;
    Some(lowered.core).filter(|core| !core.is_empty())
}

impl Game {
    /// ルールをコンパイルする。`place` は、誤りの位置の前に付ける名前(ファイルのパスなど)。
    ///
    /// # Errors
    /// コンパイルできないとき、誤りの一覧(1行に1つ。`place:行:桁: error: 文`)。始めの状態や決着の条件が、
    /// 始めから実行時エラーになるときも。
    pub fn compile(place: &str, rules: &str) -> Result<Self, String> {
        let registry = registry().map_err(|e| e.to_string())?;
        let script =
            Script::compile(&sources(rules), registry, &options()).map_err(|e| match e {
                Error::Compile(all) => lines(place, &all, Severity::Error).join("\n"),
                e => e.to_string(),
            })?;
        let mut game = Game {
            warnings: lines(place, script.warnings(), Severity::Warning),
            script,
            commands: Vec::new(),
            steps: Vec::new(),
            roles: Vec::new(),
            first: (Value::Unit, Status::Running),
        };
        let steps: Vec<String> = game.read("game::__steps", Vec::new())?;
        game.steps = steps
            .into_iter()
            .map(|name| Step {
                call: call_name(&name),
                name,
            })
            .collect();
        let commands: Vec<(String, Vec<(String, String)>)> =
            game.read("game::__commands", Vec::new())?;
        game.commands = commands
            .into_iter()
            .map(|(name, params)| Declared::new(&game.script.program, &name, params))
            .collect::<Result<_, _>>()?;
        let roles: Vec<String> = game.read("game::__roles", Vec::new())?;
        game.roles = roles.iter().map(|name| intern(name)).collect();
        let first = game.call(INIT, Vec::new())?;
        let status = game
            .status(&first)
            .map_err(|e| stop_text("finish", 0, &e))?;
        game.first = (first, status);
        Ok(game)
    }

    /// [`rule_file!`](crate::rule_file) が使う。
    #[doc(hidden)]
    pub fn embedded(place: &str, rules: &str) -> Self {
        let game = Game::compile(place, rules).unwrap_or_else(|e| panic!("{e}"));
        for warning in game.warnings() {
            eprintln!("{warning}");
        }
        game
    }

    /// コンパイルの警告(1行に1つ。誤りと同じ形)。
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    fn call(&self, name: &str, args: Vec<Value>) -> Result<Value, String> {
        self.script
            .call(name, args)
            .map_err(|e| messages().vm_error(&e))
    }

    pub(super) fn read<T: FromValue>(&self, name: &str, args: Vec<Value>) -> Result<T, String> {
        T::from_value(&self.call(name, args)?).ok_or_else(|| {
            tr!(
                "the value of {name} has the wrong shape",
                "{name} の値の形が違います"
            )
        })
    }

    pub(super) fn status(&self, state: &Value) -> Result<Status, String> {
        // 決着の結果と、入力を待っていれば待っている役割(役割を書かない wait なら空)
        let (result, waiting): (Option<String>, Option<Vec<String>>) =
            self.read(STATUS, vec![state.clone()])?;
        Ok(match (result, waiting) {
            (Some(result), _) => Status::finished(result),
            (None, Some(from)) => {
                // 同じ役割を2つの wait に書いても1つにし、宣言した順に並べる
                let from = self.roles.iter().filter(|r| from.iter().any(|f| f == *r));
                Status::awaiting_from(from.copied())
            }
            (None, None) => Status::Running,
        })
    }

    /// 出来事の文言。書いていなければ、値をそのまま出す。
    pub(super) fn say(&self, event: &Value) -> Result<String, String> {
        let text: Option<String> = self.read(SAY, vec![event.clone()])?;
        Ok(text.unwrap_or_else(|| event.to_repl_text().replacen("Event::", "", 1)))
    }

    pub(super) fn show(&self, state: &Value) -> Result<Vec<String>, String> {
        self.read(SHOW, vec![state.clone()])
    }

    pub(super) fn parse(&self, name: &str, args: &[&str]) -> Result<Command, ParseCommandError> {
        let (index, declared) = self
            .commands
            .iter()
            .enumerate()
            .find(|(_, c)| c.name == name)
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
        Ok(Command {
            index,
            name: declared.name,
            args: values.collect::<Result<_, _>>()?,
            words: args.iter().map(ToString::to_string).collect(),
        })
    }

    /// コマンドと毎ステップのルールの一覧(`--commands`)。
    pub fn describe(&self) -> String {
        let mut out = String::from(pick!("commands:\n", "コマンド:\n"));
        for c in &self.commands {
            let params = c
                .params
                .iter()
                .map(|p| format!(" <{}: {}>", p.name, p.type_text()));
            out.push_str(&format!("  {}{}\n", c.name, params.collect::<String>()));
        }
        out.push_str(pick!(
            "rules applied every step:\n",
            "毎ステップのルール:\n"
        ));
        for (i, step) in self.steps.iter().enumerate() {
            out.push_str(&format!("  {}. {}\n", i + 1, step.name));
        }
        if !self.roles.is_empty() {
            out.push_str(&tr!(
                "roles (#!as): {}\n",
                "役割(#!as): {}\n",
                self.roles.join(pick!(", ", "・"))
            ));
        }
        out
    }

    /// `omochabox_runtime::Entry::describe_json` と同じ形の説明(JSON の1行)。
    ///
    /// 引数には、選ぶ値の一覧 `options`(列挙と bool。ほかは空)を足す。`step` はログでのステップの呼び名。
    pub fn describe_json(&self, name: &str) -> String {
        let list = |items: Vec<String>| format!("[{}]", items.join(","));
        let commands = self.commands.iter().map(|c| {
            let params = c.params.iter().map(|p| {
                format!(
                    "{{\"name\":{},\"type\":{},\"options\":{}}}",
                    json(p.name),
                    json(&p.type_text()),
                    list(p.kind.options().iter().map(|o| json(o)).collect())
                )
            });
            format!(
                "{{\"name\":{},\"params\":{},\"staging\":false}}",
                json(c.name),
                list(params.collect())
            )
        });
        let steps = self.steps.iter().enumerate();
        let steps =
            steps.map(|(i, s)| format!("{{\"name\":{},\"order\":{}}}", json(&s.name), i + 1));
        let roles = if self.roles.is_empty() {
            "null".to_string()
        } else {
            list(self.roles.iter().map(|r| json(r)).collect())
        };
        format!(
            "{{\"name\":{},\"step\":{},\"commands\":{},\"on_step\":{},\"status\":true,\"clock\":false,\"roles\":{roles},\"starts\":[]}}",
            json(name),
            json(pick!("step", "ステップ")),
            list(commands.collect()),
            list(steps.collect())
        )
    }
}

fn call_name(rule: &str) -> String {
    format!("{MODULE}::__call_{rule}")
}

/// ゲームのファイルの中の診断を、1つ1行にする(行と桁つき)。
fn lines(place: &str, all: &[Diagnostic], severity: Severity) -> Vec<String> {
    let m = messages();
    let text = |d: &Diagnostic| {
        let line = m.diagnostic_line(place, d);
        let line = line
            .replace("（方言 'rule'）", "")
            .replace(" (dialect 'rule')", "");
        // 方言の誤りの文は「日本語␟英語」(rule.yomi)。位置は日本語の前にある
        match line.split_once('␟') {
            Some((ja, _)) if pick!(false, true) => ja.to_string(),
            Some((head, en)) => {
                let place = head.split_inclusive("error: ").next().unwrap_or_default();
                format!("{place}{en}")
            }
            None => line,
        }
    };
    all.iter()
        .filter(|d| d.module != DIALECT && d.severity == severity)
        .map(text)
        .collect()
}

/// JSON の文字列(名前と型だけに使う。制御文字は `\u` で書く)。
fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 名前を `'static` にする。同じ名前は使い回すので、同じゲームを書き換え続けても増え続けない。
fn intern(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut all = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    match all.get(name) {
        Some(known) => known,
        None => {
            let new: &'static str = Box::leak(name.into());
            all.insert(new);
            new
        }
    }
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

impl Declared {
    fn new(program: &Program, name: &str, params: Vec<(String, String)>) -> Result<Self, String> {
        let call = call_name(name);
        let entry = program.fn_entry(&call).ok_or_else(|| {
            tr!(
                "the fn of the command {name} is missing",
                "コマンド {name} の fn がありません"
            )
        })?;
        let params = params
            .into_iter()
            .zip(entry.params().iter().skip(1)) // 1つ目は状態
            .map(|((param, text), ty)| {
                let kind = Kind::of(ty, program).ok_or_else(|| {
                    tr!(
                        "the type {text} of the argument {param} of the command {name} cannot be written in a script (use int, bool, str or an enum without values)",
                        "コマンド {name} の引数 {param} の型 {text} は、台本に書けません(int・bool・str か、値を持たない enum にしてください)"
                    )
                })?;
                Ok(Param { name: intern(&param), text, kind })
            })
            .collect::<Result<_, String>>()?;
        Ok(Declared {
            name: intern(name),
            call,
            params,
        })
    }
}

impl Param {
    /// 説明に出す型。列挙は、書ける名前を並べる。
    fn type_text(&self) -> String {
        match &self.kind {
            Kind::Enum(..) => self.kind.options().join(" | "),
            _ => self.text.clone(),
        }
    }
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

    /// 選ぶ引数の、台本に書ける値の一覧(選ぶものでなければ空)。
    pub(super) fn options(&self) -> Vec<&str> {
        match self {
            Kind::Enum(_, all) => all.iter().map(|(n, _)| n.as_str()).collect(),
            Kind::Bool => vec!["true", "false"],
            Kind::Int | Kind::Str => Vec::new(),
        }
    }

    fn parse(&self, text: &str) -> Result<Value, String> {
        Ok(match self {
            Kind::Int => text
                .parse::<i64>()
                .map_err(|_| tr!("write an integer", "整数を書いてください"))?
                .into_value(),
            Kind::Bool => match text {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                _ => return Err(tr!("write true or false", "true か false を書いてください")),
            },
            Kind::Str => text.to_string().into_value(),
            Kind::Enum(ty, all) => {
                let Some((_, variant)) = all.iter().find(|(n, _)| n == text) else {
                    return Err(tr!(
                        "write one of {}",
                        "{} のどれかを書いてください",
                        self.options().join(pick!(", ", "・"))
                    ));
                };
                Value::Enum(EnumValue::new(ty.as_str(), variant.as_str(), Vec::new()).into())
            }
        })
    }
}
