//! The body of the command-line program (`sim`) that runs scenario scripts.
//!
//! Register your rule sets under a name and call `main`:
//!
//! ```ignore
//! use omochabox_runtime::cli::{self, Entry};
//!
//! fn main() -> std::process::ExitCode {
//!     cli::main(&[Entry::new::<my_game_text::Text>("my_game")])   // Text: Narrate
//! }
//! ```
//!
//! Usage: `sim <rule set> <script> [--format text|jsonl|brief] [--as <role> | --referee] [--from <start>] [--expand]` / `sim <rule set> --commands [--format jsonl]`
//!
//! `--commands --format jsonl` describes a rule set as one line of JSON: the commands and their argument types, the
//! step rules, whether it has a status and a clock, the roles and the starting positions. It lets an AI check the
//! vocabulary before writing scripts and tests ([`Entry::describe_json`]).
//!
//! `#!as role` / `#!format format` at the top of a script apply when `--as` / `--format` are not given.

use omochabox::{__pick as pick, __tr as tr};
use std::fmt::{Debug, Display};
use std::io::{self, Write};
use std::process::ExitCode;
use std::str::FromStr;

use omochabox::{RuleSet, Visibility};

use crate::report::{
    json_str, run, run_as, EventOf, Format, Narrate, NarrateAs, RoleOf, StartFn, Starts, StateOf,
};
use crate::runtime::ValueRuntime;
use crate::scenario::{header, ScenarioError};

/// A rule set that can be chosen by name. Function pointers hide the differences in type, so entries fit in one list.
#[derive(Clone, Copy)]
pub struct Entry {
    /// The name of the rule set on the command line
    pub name: &'static str,
    render: Render,
    describe: fn() -> String,
    describe_json: fn() -> String,
    /// The names of the roles (only when registered with `with_roles`; `Visibility::roles` of the `Default` state)
    roles: Option<fn() -> Vec<String>>,
    expand: fn(&str) -> Result<String, ScenarioError>,
    /// The log as a role sees it (only when registered with `with_roles`)
    render_as: Option<RenderAs>,
    /// The names of the starting positions (only when registered with `starts`)
    starts: &'static [&'static str],
}

/// A function that turns a script into a log. The third argument is `--from` of the CLI (a starting position).
type Render = fn(&str, Format, Option<&str>) -> Result<String, ScenarioError>;
/// A function that takes a role name and makes a log. `Err(reason)` if the role cannot be read.
type RenderAs =
    fn(&str, Format, &str, Option<&str>) -> Result<Result<String, ScenarioError>, String>;

impl Entry {
    /// Registers the display `N` (and its rule set `N::Rules`) as `name`. The initial state is `Default`.
    pub const fn new<N>(name: &'static str) -> Self
    where
        N: Narrate,
        StateOf<N>: Default,
        EventOf<N>: Debug,
    {
        Self {
            name,
            render: render_default::<N>,
            describe: describe::<N>,
            describe_json: describe_json::<N>,
            roles: None,
            expand: crate::scenario::expand::<N::Rules>,
            render_as: None,
            starts: &[],
        }
    }

    /// Like `new`, and also uses the roles of the rule set (`omochabox::Visibility`).
    /// `--as <role>` of the CLI prints the log as that role sees it, with events and commands hidden and `show`
    /// written by `NarrateAs::state_as`. Without `--as` the log is the referee's, which shows everything.
    pub const fn with_roles<N>(name: &'static str) -> Self
    where
        N: NarrateAs,
        N::Rules: Visibility,
        StateOf<N>: Default,
        EventOf<N>: Debug,
        <RoleOf<N> as FromStr>::Err: Display,
    {
        Self {
            name,
            render: render_default::<N>,
            describe: describe::<N>,
            describe_json: describe_json::<N>,
            roles: Some(role_names::<N::Rules>),
            expand: crate::scenario::expand::<N::Rules>,
            render_as: Some(render_as::<N>),
            starts: &[],
        }
    }

    /// Uses named starting positions (`Starts`). Choose one with `#!from name` at the top of a script or `--from name`
    /// of the CLI. Pass the same display type you registered, as in `Entry::new::<N>("name").starts::<N>()`.
    /// For an entry with roles (`with_roles`), use [`Entry::starts_as`].
    ///
    /// # Panics
    ///
    /// If used on an entry with roles (`with_roles`).
    pub const fn starts<N>(mut self) -> Self
    where
        N: Starts,
        StateOf<N>: Default,
        EventOf<N>: Debug,
    {
        assert!(
            self.render_as.is_none(),
            "use starts_as for an entry with roles (with_roles)"
        );
        self.render = render_starts::<N>;
        self.starts = N::STARTS;
        self
    }

    /// [`Entry::starts`] for an entry with roles (`with_roles`): starting positions also work in the log of a role.
    pub const fn starts_as<N>(mut self) -> Self
    where
        N: NarrateAs + Starts,
        N::Rules: Visibility,
        StateOf<N>: Default,
        EventOf<N>: Debug,
        <RoleOf<N> as FromStr>::Err: Display,
    {
        self.render = render_starts::<N>;
        self.render_as = Some(render_as_starts::<N>);
        self.starts = N::STARTS;
        self
    }

    /// Whether roles can be chosen (registered with `with_roles`).
    pub fn has_roles(&self) -> bool {
        self.render_as.is_some()
    }

    /// Runs a script and returns the log as `role` sees it (a name, as `Visibility::Role` is written).
    /// Returns `Err(reason)` if the entry has no roles or the role name cannot be read.
    ///
    /// # Errors
    ///
    /// The outer `Err` means that the entry has no roles or that the role name cannot be read.
    /// The inner `Err` is the same as for [`Entry::render`].
    pub fn render_as(
        &self,
        source: &str,
        format: Format,
        role: &str,
    ) -> Result<Result<String, ScenarioError>, String> {
        self.render_as_from(source, format, role, None)
    }

    /// [`Entry::render_as`] with the name of a starting position (`--from` of the CLI).
    ///
    /// # Errors
    ///
    /// The same as [`Entry::render_as`]. The inner `Err` also covers a name that differs from `#!from` in the script.
    pub fn render_as_from(
        &self,
        source: &str,
        format: Format,
        role: &str,
        from: Option<&str>,
    ) -> Result<Result<String, ScenarioError>, String> {
        match self.render_as {
            Some(f) => f(source, format, role, from),
            None => Err(tr!(
                "the rule set `{}` has no roles to choose from (register it with Entry::with_roles)", "ルール集合「{}」は役割を選べません(Entry::with_roles で登録する)",
                self.name
            )),
        }
    }

    /// Runs a script on the standard runtime, which holds the state as a value, and returns the referee's log in
    /// `format`. `#!from name` at the top of the script starts from that position (registered with `starts`), and
    /// `#!quiet` also applies. `#!as` / `#!format` are ignored: to run a script the way it asks, use [`Entry::run`].
    ///
    /// # Errors
    ///
    /// If the script cannot be read (a format error, an unknown command, a bad argument, an unregistered starting
    /// position and so on), or a bounded advance (`step until … max N`) exceeds its limit. Errors have a line number.
    pub fn render(&self, source: &str, format: Format) -> Result<String, ScenarioError> {
        (self.render)(source, format, None)
    }

    /// [`Entry::render`] with the name of a starting position (`--from` of the CLI). It is an error if the name differs
    /// from `#!from` in the script.
    ///
    /// # Errors
    ///
    /// If the script cannot be read (a format error, an unknown command, a bad argument, an unregistered starting
    /// position and so on), a bounded advance (`step until … max N`) exceeds its limit, or the starting position differs
    /// from `#!from` in the script. Errors have a line number.
    pub fn render_from(
        &self,
        source: &str,
        format: Format,
        from: Option<&str>,
    ) -> Result<String, ScenarioError> {
        (self.render)(source, format, from)
    }

    /// Runs a script the way its header asks and returns the log. This is the standard entry point for snapshot tests.
    ///
    /// With `#!as role` the log is the one that role sees (otherwise the referee's), and with `#!format` it is in that
    /// format (otherwise text). `#!from` / `#!quiet` also apply. If an entry without roles (`with_roles`) has `#!as`, or
    /// the role name cannot be read, the result is an error on that line.
    ///
    /// # Errors
    ///
    /// If the script cannot be read (a format error, an unknown command, a bad argument, an unregistered starting
    /// position and so on), a bounded advance (`step until … max N`) exceeds its limit, the header is wrong, or `#!as` is
    /// used on an entry without roles. Errors have a line number.
    pub fn run(&self, source: &str) -> Result<String, ScenarioError> {
        let header = header(source)?;
        let format = header.format.map_or(Format::Text, |(_, f)| f);
        match &header.role {
            None => self.render(source, format),
            Some((line, role)) => self
                .render_as(source, format, role)
                .unwrap_or_else(|message| {
                    Err(ScenarioError {
                        line: *line,
                        message,
                    })
                }),
        }
    }

    /// Returns the script expanded into a flat script (`--expand`), without `repeat` / `def` / `call` / `@+N`.
    ///
    /// # Errors
    ///
    /// If the script cannot be read (a format error, an unknown command and so on). Errors have a line number.
    pub fn expand(&self, source: &str) -> Result<String, ScenarioError> {
        (self.expand)(source)
    }

    /// The list of commands and step rules (`--commands`).
    pub fn describe(&self) -> String {
        let mut out = (self.describe)();
        if !self.starts.is_empty() {
            out.push_str(pick!(
                "starting positions (#!from / --from):\n",
                "開始局面(#!from / --from):\n"
            ));
            for name in self.starts {
                out.push_str(&format!("  {name}\n"));
            }
        }
        out
    }
}

impl Entry {
    /// Describes the rule set as one line of JSON (`--commands --format jsonl`), for AI and tools.
    ///
    /// Fields: `name` (the registered name), `step` (what a step is called), `commands` (`name`, `params` with `name` and
    /// `type`, `staging`), `on_step` (`name` and `order`, in execution order), `status` / `clock` (whether
    /// `#[rule(status)]` / `#[rule(clock)]` is declared), `roles` (an array of the role names in the initial state for an
    /// entry with `with_roles`, otherwise `null`) and `starts` (the names of the starting positions).
    /// Fields may be added during 0.x.
    pub fn describe_json(&self) -> String {
        let body = (self.describe_json)();
        let roles = match self.roles {
            Some(f) => json_array(f().iter().map(|r| json_str(r))),
            None => "null".to_string(),
        };
        let starts = json_array(self.starts.iter().map(|s| json_str(s)));
        format!(
            "{{\"name\":{},{body},\"roles\":{roles},\"starts\":{starts}}}",
            json_str(self.name)
        )
    }
}

fn json_array(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(","))
}

/// The fields that depend only on the rule set (the contents of `describe_json`, without the outer `{}`).
fn describe_json<N: Narrate>() -> String {
    let commands = json_array(N::Rules::COMMANDS.iter().map(|spec| {
        let params = json_array(spec.params.iter().enumerate().map(|(i, name)| {
            let ty = spec.types.get(i).copied().unwrap_or("");
            format!("{{\"name\":{},\"type\":{}}}", json_str(name), json_str(ty))
        }));
        format!(
            "{{\"name\":{},\"params\":{params},\"staging\":{}}}",
            json_str(spec.name),
            spec.staging
        )
    }));
    let on_step = json_array(
        N::Rules::ON_STEP
            .iter()
            .map(|r| format!("{{\"name\":{},\"order\":{}}}", json_str(r.name), r.order)),
    );
    format!(
        "\"step\":{},\"commands\":{commands},\"on_step\":{on_step},\"status\":{},\"clock\":{}",
        json_str(N::STEP),
        N::Rules::HAS_STATUS,
        N::Rules::HAS_CLOCK
    )
}

/// The names of the roles in the initial state (`Default`).
fn role_names<R>() -> Vec<String>
where
    R: Visibility,
    R::State: Default,
{
    R::roles(&R::State::default())
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// Finds a rule set by name.
pub fn find<'a>(entries: &'a [Entry], name: &str) -> Option<&'a Entry> {
    entries.iter().find(|e| e.name == name)
}

/// The state a script starts from: the starting position if there is `#!from` (or `--from` of the CLI), otherwise
/// `Default`.
pub(crate) fn initial_state<S: Default>(
    source: &str,
    from: Option<&str>,
    start: Option<StartFn<S>>,
    names: &[&str],
) -> Result<S, ScenarioError> {
    let script = header(source)?.from;
    let (line, name) = match (script, from) {
        (None, None) => return Ok(S::default()),
        (Some((line, name)), None) => (line, name),
        (None, Some(name)) => (1, name.to_string()),
        (Some((line, name)), Some(cli)) if name == cli => (line, name),
        (Some((line, name)), Some(cli)) => {
            return Err(ScenarioError {
                line,
                message: tr!(
                    "`#!from {name}` in the script differs from --from {cli}",
                    "台本の `#!from {name}` と --from {cli} が違います"
                ),
            })
        }
    };
    let Some(start) = start else {
        return Err(ScenarioError {
            line,
            message: pick!("this rule set has no starting positions (register them with Entry::starts / Coverage::starts)", "このルール集合には開始局面がありません(Entry::starts / Coverage::starts で登録する)")
                .to_string(),
        });
    };
    start(&name).ok_or_else(|| ScenarioError {
        line,
        message: tr!(
            "there is no starting position `{name}` (available: {})",
            "開始局面「{name}」はありません(あるのは: {})",
            names.join(" / ")
        ),
    })
}

fn render_default<N>(
    source: &str,
    format: Format,
    from: Option<&str>,
) -> Result<String, ScenarioError>
where
    N: Narrate,
    StateOf<N>: Default,
    EventOf<N>: Debug,
{
    let state = initial_state::<StateOf<N>>(source, from, None, &[])?;
    run::<N, _>(source, ValueRuntime::<N::Rules>::from_state(state), format)
}

fn render_starts<N>(
    source: &str,
    format: Format,
    from: Option<&str>,
) -> Result<String, ScenarioError>
where
    N: Starts,
    StateOf<N>: Default,
    EventOf<N>: Debug,
{
    let state = initial_state(source, from, Some(N::start), N::STARTS)?;
    run::<N, _>(source, ValueRuntime::<N::Rules>::from_state(state), format)
}

fn render_as<N>(
    source: &str,
    format: Format,
    role: &str,
    from: Option<&str>,
) -> Result<Result<String, ScenarioError>, String>
where
    N: NarrateAs,
    N::Rules: Visibility,
    StateOf<N>: Default,
    EventOf<N>: Debug,
    <RoleOf<N> as FromStr>::Err: Display,
{
    render_as_with::<N>(source, format, role, from, None, &[])
}

fn render_as_starts<N>(
    source: &str,
    format: Format,
    role: &str,
    from: Option<&str>,
) -> Result<Result<String, ScenarioError>, String>
where
    N: NarrateAs + Starts,
    N::Rules: Visibility,
    StateOf<N>: Default,
    EventOf<N>: Debug,
    <RoleOf<N> as FromStr>::Err: Display,
{
    render_as_with::<N>(source, format, role, from, Some(N::start), N::STARTS)
}

fn render_as_with<N>(
    source: &str,
    format: Format,
    role: &str,
    from: Option<&str>,
    start: Option<StartFn<StateOf<N>>>,
    names: &[&str],
) -> Result<Result<String, ScenarioError>, String>
where
    N: NarrateAs,
    N::Rules: Visibility,
    StateOf<N>: Default,
    EventOf<N>: Debug,
    <RoleOf<N> as FromStr>::Err: Display,
{
    let role: RoleOf<N> = role.parse().map_err(|e| {
        tr!(
            "cannot read the role (--as / #!as): {e}",
            "見る人(--as / #!as)を読めません: {e}"
        )
    })?;
    let state = match initial_state(source, from, start, names) {
        Ok(state) => state,
        Err(e) => return Ok(Err(e)),
    };
    Ok(run_as::<N, _>(
        source,
        ValueRuntime::<N::Rules>::from_state(state),
        format,
        Some(&role),
    ))
}

/// The list of commands and step rules. Staging commands (`staging`) go under their own heading.
pub fn describe<N: Narrate>() -> String {
    let line = |spec: &omochabox::CommandSpec| {
        format!(
            "  {}\n",
            format!("{} {}", spec.name, spec.params.join(" ")).trim_end()
        )
    };
    let mut out = String::from(pick!("commands:\n", "コマンド:\n"));
    for spec in N::Rules::COMMANDS.iter().filter(|s| !s.staging) {
        out.push_str(&line(spec));
    }
    if N::Rules::COMMANDS.iter().any(|s| s.staging) {
        out.push_str(pick!(
            "staging commands (to build positions for scripts and tests):\n",
            "仕込みのコマンド(台本・テストの局面づくり用):\n"
        ));
        for spec in N::Rules::COMMANDS.iter().filter(|s| s.staging) {
            out.push_str(&line(spec));
        }
    }
    out.push_str(&tr!(
        "rules applied every step ({}):\n",
        "毎ステップ({})のルール:\n",
        N::STEP
    ));
    for rule in N::Rules::ON_STEP {
        out.push_str(&format!("  {}. {}\n", rule.order, rule.name));
    }
    out
}

/// Writes to standard output. A receiver that closes early (`| head` and the like) counts as a normal end.
fn print_out(text: &str) -> ExitCode {
    match write_out(&mut std::io::stdout().lock(), text) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!(
                "{}",
                tr!(
                    "cannot write to standard output: {e}",
                    "標準出力に書けません: {e}"
                )
            );
            ExitCode::FAILURE
        }
    }
}

fn write_out(out: &mut impl Write, text: &str) -> io::Result<()> {
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        done => done,
    }
}

fn usage(entries: &[Entry]) -> ExitCode {
    let names: Vec<&str> = entries.iter().map(|e| e.name).collect();
    let text = pick!(
        "usage: sim <rule set> <script> [--format text|jsonl|brief]
       sim <rule set> <script> --as <role>   (the log as a role sees it, for rule sets registered with Entry::with_roles)
       sim <rule set> <script> --referee   (the referee's log, whatever #!as in the script says)
       (#!as / #!format at the top of a script apply when --as / --format are not given)
       sim <rule set> <script> --expand   (print the expanded, flat script)
       sim <rule set> <script> --from <start>   (start from a position registered with Entry::starts)
       sim <rule set> --commands [--format jsonl]   (list the commands; jsonl prints one line of JSON)",
        "使い方: sim <ルール集合> <台本> [--format text|jsonl|brief]
        sim <ルール集合> <台本> --as <役割>   (役割から見たログ。Entry::with_roles で登録したもの)
        sim <ルール集合> <台本> --referee   (台本の #!as によらず審判から見たログ)
        (台本の先頭の #!as / #!format は、--as / --format を付けなかったときに効く)
        sim <ルール集合> <台本> --expand   (展開後の平らな台本を出す)
        sim <ルール集合> <台本> --from <開始局面>   (Entry::starts で登録した局面から始める)
        sim <ルール集合> --commands [--format jsonl]   (コマンドの一覧。jsonl なら JSON の1行)"
    );
    eprintln!("{text}");
    eprintln!(
        "{}",
        tr!("rule sets: {}", "ルール集合: {}", names.join(" / "))
    );
    ExitCode::from(2)
}

/// 台本を読む。読めなければ理由を出して `None`。
fn read_script(path: &str) -> Option<String> {
    std::fs::read_to_string(path)
        .map_err(|e| {
            eprintln!(
                "{}",
                tr!("cannot read {path}: {e}", "{path} を読めません: {e}")
            );
        })
        .ok()
}

/// Reads the command-line arguments and runs.
pub fn main(entries: &[Entry]) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    main_with(entries, &args)
}

/// Runs with the given arguments (the body of `main`).
pub fn main_with(entries: &[Entry], args: &[String]) -> ExitCode {
    let Some((name, rest)) = args.split_first() else {
        return usage(entries);
    };
    let Some(entry) = find(entries, name) else {
        eprintln!(
            "{}",
            tr!(
                "the rule set `{name}` is not registered",
                "ルール集合「{name}」は登録されていません"
            )
        );
        return usage(entries);
    };

    let mut path = None;
    let mut format: Option<Format> = None;
    let mut referee = false;
    let mut expand = false;
    let mut role: Option<&str> = None;
    let mut from: Option<&str> = None;
    let mut commands = false;
    let mut iter = rest.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--commands" => commands = true,
            "--expand" => expand = true,
            "--referee" => referee = true,
            "--as" => match iter.next() {
                Some(r) => role = Some(r.as_str()),
                None => return usage(entries),
            },
            "--from" => match iter.next() {
                Some(f) => from = Some(f.as_str()),
                None => return usage(entries),
            },
            "--format" => match iter.next().map(String::as_str) {
                Some("text") => format = Some(Format::Text),
                Some("jsonl") => format = Some(Format::JsonLines),
                Some("brief") => format = Some(Format::Brief),
                _ => return usage(entries),
            },
            other if !other.starts_with("--") && path.is_none() => path = Some(other),
            _ => return usage(entries),
        }
    }
    if commands {
        // 説明: jsonl なら JSON の1行、ほかは人が読む一覧
        return if format == Some(Format::JsonLines) {
            print_out(&(entry.describe_json() + "\n"))
        } else {
            print_out(&entry.describe())
        };
    }
    let Some(path) = path else {
        return usage(entries);
    };
    let Some(source) = read_script(path) else {
        return ExitCode::FAILURE;
    };
    if referee && role.is_some() {
        eprintln!(
            "{}",
            tr!(
                "--as and --referee cannot be used together",
                "--as と --referee は一緒に使えません"
            )
        );
        return usage(entries);
    }
    // 台本の先頭の指定(#!as / #!format)は、CLI で指定しなかったものにだけ効く
    let script = match header(&source) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("{path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let format = format.unwrap_or(script.format.map_or(Format::Text, |(_, f)| f));
    let role = match (role, referee) {
        (Some(r), _) => Some(r),
        (None, true) => None,
        (None, false) => script.role.as_ref().map(|(_, r)| r.as_str()),
    };
    let result = if expand {
        entry.expand(&source)
    } else if let Some(role) = role {
        match entry.render_as_from(&source, format, role, from) {
            Ok(result) => result,
            Err(message) => {
                eprintln!("{message}");
                return ExitCode::from(2);
            }
        }
    } else {
        entry.render_from(&source, format, from)
    };
    match result {
        Ok(out) => print_out(&out),
        Err(e) => {
            eprintln!("{path}: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Failing(io::ErrorKind);

    impl Write for Failing {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(self.0.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn 受け手が閉じた出力は失敗にせず_ほかの書き込みの失敗は伝える() {
        assert!(write_out(&mut Failing(io::ErrorKind::BrokenPipe), "log").is_ok());
        let e = write_out(&mut Failing(io::ErrorKind::PermissionDenied), "log").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
    }
}
