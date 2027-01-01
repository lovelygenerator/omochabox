//! 台本を実行する CLI(`sim`)の本体。
//!
//! 使う側は、ルール集合を名前つきで登録して `main` を呼ぶだけでよい:
//!
//! ```ignore
//! use omochabox_runtime::cli::{self, Entry};
//!
//! fn main() -> std::process::ExitCode {
//!     cli::main(&[Entry::new::<my_game_text::Text>("my_game")])   // Text: Narrate
//! }
//! ```
//!
//! 使い方: `sim <ルール集合> <台本> [--format text|jsonl|brief] [--as <役割> | --referee] [--from <開始局面>] [--expand]` / `sim <ルール集合> --commands [--format jsonl]`
//!
//! `--commands --format jsonl` は、ルール集合の説明(コマンドと引数の型・毎ステップのルール・進行の状態と時計の有無・役割・開始局面)を
//! JSON の1行で出す(AI が台本・テストを書く前に語彙を確かめる用。[`Entry::describe_json`])。
//!
//! 台本の先頭の `#!as 役割` / `#!format 形式` は、`--as` / `--format` を付けなかったときに効く。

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

/// 名前で選べるルール集合。型の違いを関数ポインタに閉じ込めて、一覧に並べられるようにする。
#[derive(Clone, Copy)]
pub struct Entry {
    /// CLI で指定するルール集合の名前
    pub name: &'static str,
    render: Render,
    describe: fn() -> String,
    describe_json: fn() -> String,
    /// 役割の名前の一覧(`with_roles` で登録したときだけ。初期状態 `Default` での `Visibility::roles`)
    roles: Option<fn() -> Vec<String>>,
    expand: fn(&str) -> Result<String, ScenarioError>,
    /// 役割から見たログ(`with_roles` で登録したときだけ)
    render_as: Option<RenderAs>,
    /// 開始局面の名前(`starts` で登録したときだけ)
    starts: &'static [&'static str],
}

/// 台本をログにする関数。3つ目は CLI の `--from`(開始局面の名前)。
type Render = fn(&str, Format, Option<&str>) -> Result<String, ScenarioError>;
/// 役割の名前を受け取ってログにする関数。役割を読めなければ `Err(読めない理由)`。
type RenderAs =
    fn(&str, Format, &str, Option<&str>) -> Result<Result<String, ScenarioError>, String>;

impl Entry {
    /// 表示 `N`(とそのルール集合 `N::Rules`)を `name` で登録する。初期状態は `Default`。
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

    /// `new` に加えて、ルール集合の役割(`omochabox::Visibility`)を使う。
    /// CLI の `--as <役割>` で、その役割から見たログ(伏せたイベント・コマンド、`NarrateAs::state_as` の `show`)を出す。
    /// `--as` を付けなければ審判から見たログ(全部見える)。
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

    /// 名前つきの開始局面(`Starts`)を使う。台本の先頭の `#!from 名前` か CLI の `--from 名前` で選ぶ。
    /// `Entry::new::<N>("名前").starts::<N>()` のように、登録した表示の型と同じ型を渡す。
    /// 役割つきの登録(`with_roles`)には [`Entry::starts_as`] を使う。
    ///
    /// # Panics
    ///
    /// 役割つきの登録(`with_roles`)に使ったとき。
    pub const fn starts<N>(mut self) -> Self
    where
        N: Starts,
        StateOf<N>: Default,
        EventOf<N>: Debug,
    {
        assert!(
            self.render_as.is_none(),
            "役割つきの登録(with_roles)には starts_as を使ってください"
        );
        self.render = render_starts::<N>;
        self.starts = N::STARTS;
        self
    }

    /// [`Entry::starts`] の役割つきの登録(`with_roles`)用。役割から見たログでも開始局面を選べる。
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

    /// 役割を選べるか(`with_roles` で登録したか)。
    pub fn has_roles(&self) -> bool {
        self.render_as.is_some()
    }

    /// 台本を、役割 `role`(名前。`Visibility::Role` の表記)から見たログにする。
    /// 役割を選べない登録か、役割の名前を読めなければ `Err(理由)`。
    ///
    /// # Errors
    ///
    /// 外側の `Err` は、役割を選べない登録か、役割の名前を読めないとき。
    /// 内側の `Err` は [`Entry::render`] と同じ。
    pub fn render_as(
        &self,
        source: &str,
        format: Format,
        role: &str,
    ) -> Result<Result<String, ScenarioError>, String> {
        self.render_as_from(source, format, role, None)
    }

    /// [`Entry::render_as`] に、開始局面の名前(CLI の `--from`)を渡すもの。
    ///
    /// # Errors
    ///
    /// [`Entry::render_as`] と同じ。開始局面の名前が台本の `#!from` と違うときも内側の `Err`。
    pub fn render_as_from(
        &self,
        source: &str,
        format: Format,
        role: &str,
        from: Option<&str>,
    ) -> Result<Result<String, ScenarioError>, String> {
        match self.render_as {
            Some(f) => f(source, format, role, from),
            None => Err(format!(
                "ルール集合「{}」は役割を選べません(Entry::with_roles で登録する)",
                self.name
            )),
        }
    }

    /// 台本を標準のランタイム(状態を値で持つ)で実行し、審判から見た `format` のログにする。
    /// 台本の先頭に `#!from 名前` があれば、その開始局面(`starts` で登録)から始める。`#!quiet` も効く。
    /// `#!as` / `#!format` は見ない(台本の指定どおりに実行するのは [`Entry::run`])。
    ///
    /// # Errors
    ///
    /// 台本を読めない(書式の誤り・知らないコマンド・引数の誤り・登録にない開始局面など)か、
    /// 上限つきの進め(`step until … max N`)が上限を超えたとき。エラーは行番号つき。
    pub fn render(&self, source: &str, format: Format) -> Result<String, ScenarioError> {
        (self.render)(source, format, None)
    }

    /// [`Entry::render`] に、開始局面の名前(CLI の `--from`)を渡すもの。台本の `#!from` と違う名前ならエラー。
    ///
    /// # Errors
    ///
    /// 台本を読めない(書式の誤り・知らないコマンド・引数の誤り・登録にない開始局面など)か、
    /// 上限つきの進め(`step until … max N`)が上限を超えたとき。エラーは行番号つき。 開始局面の名前が台本の `#!from` と違うときも。
    pub fn render_from(
        &self,
        source: &str,
        format: Format,
        from: Option<&str>,
    ) -> Result<String, ScenarioError> {
        (self.render)(source, format, from)
    }

    /// 台本を、台本の先頭の指定どおりに実行してログにする。スナップショットテストの標準の入口。
    ///
    /// `#!as 役割` があればその役割から見たログ(なければ審判)、`#!format` があればその形式(なければ text)。
    /// `#!from` / `#!quiet` も効く。役割を選べない登録(`with_roles` でない)に `#!as` があるか、
    /// 役割の名前を読めなければ、その行のエラー。
    ///
    /// # Errors
    ///
    /// 台本を読めない(書式の誤り・知らないコマンド・引数の誤り・登録にない開始局面など)か、
    /// 上限つきの進め(`step until … max N`)が上限を超えたとき。エラーは行番号つき。 先頭の指定が誤っている・役割を選べない登録に `#!as` があるときも。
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

    /// 台本を展開した平らな台本を返す(`--expand`)。`repeat` / `def` / `call` / `@+N` が消える。
    ///
    /// # Errors
    ///
    /// 台本を読めないとき(書式の誤り・知らないコマンドなど)。エラーは行番号つき。
    pub fn expand(&self, source: &str) -> Result<String, ScenarioError> {
        (self.expand)(source)
    }

    /// コマンドと毎ステップのルールの一覧(`--commands`)。
    pub fn describe(&self) -> String {
        let mut out = (self.describe)();
        if !self.starts.is_empty() {
            out.push_str("開始局面(#!from / --from):\n");
            for name in self.starts {
                out.push_str(&format!("  {name}\n"));
            }
        }
        out
    }
}

impl Entry {
    /// ルール集合の説明を JSON の1行で返す(`--commands --format jsonl`)。AI や道具が読む用。
    ///
    /// 項目: `name`(登録名)・`step`(1ステップの呼び名)・`commands`(`name`・`params`(`name` と `type`)・`staging`)・
    /// `on_step`(`name`・`order`。適用順)・`status` / `clock`(`#[rule(status)]` / `#[rule(clock)]` を宣言したか)・
    /// `roles`(`with_roles` の登録なら初期状態での役割の名前の配列、そうでなければ `null`)・`starts`(開始局面の名前)。
    /// 0.x の間は項目が増えうる。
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

/// ルール集合だけで決まる説明の項目(`describe_json` の中身。前後の `{}` なし)。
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

/// 初期状態(`Default`)での役割の名前。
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

/// 一覧から名前でルール集合を選ぶ。
pub fn find<'a>(entries: &'a [Entry], name: &str) -> Option<&'a Entry> {
    entries.iter().find(|e| e.name == name)
}

/// 台本を始める状態: `#!from`(か CLI の `--from`)があれば開始局面、なければ `Default`。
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
                message: format!("台本の `#!from {name}` と --from {cli} が違います"),
            })
        }
    };
    let Some(start) = start else {
        return Err(ScenarioError {
            line,
            message: "このルール集合には開始局面がありません(Entry::starts / Coverage::starts で登録する)"
                .to_string(),
        });
    };
    start(&name).ok_or_else(|| ScenarioError {
        line,
        message: format!(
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
    let role: RoleOf<N> = role
        .parse()
        .map_err(|e| format!("見る人(--as / #!as)を読めません: {e}"))?;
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

/// コマンドと毎ステップのルールの一覧。仕込みのコマンド(`staging`)は別の見出しで出す。
pub fn describe<N: Narrate>() -> String {
    let line = |spec: &omochabox::CommandSpec| {
        format!(
            "  {}\n",
            format!("{} {}", spec.name, spec.params.join(" ")).trim_end()
        )
    };
    let mut out = String::from("コマンド:\n");
    for spec in N::Rules::COMMANDS.iter().filter(|s| !s.staging) {
        out.push_str(&line(spec));
    }
    if N::Rules::COMMANDS.iter().any(|s| s.staging) {
        out.push_str("仕込みのコマンド(台本・テストの局面づくり用):\n");
        for spec in N::Rules::COMMANDS.iter().filter(|s| s.staging) {
            out.push_str(&line(spec));
        }
    }
    out.push_str(&format!("毎ステップ({})のルール:\n", N::STEP));
    for rule in N::Rules::ON_STEP {
        out.push_str(&format!("  {}. {}\n", rule.order, rule.name));
    }
    out
}

/// 標準出力に出す。受け手が先に閉じた(`| head` など)のは正常な終わり方とみなす。
fn print_out(text: &str) -> ExitCode {
    match write_out(&mut std::io::stdout().lock(), text) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("標準出力に書けません: {e}");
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
    eprintln!("使い方: sim <ルール集合> <台本> [--format text|jsonl|brief]");
    eprintln!("        sim <ルール集合> <台本> --as <役割>   (役割から見たログ。Entry::with_roles で登録したもの)");
    eprintln!("        sim <ルール集合> <台本> --referee   (台本の #!as によらず審判から見たログ)");
    eprintln!(
        "        (台本の先頭の #!as / #!format は、--as / --format を付けなかったときに効く)"
    );
    eprintln!("        sim <ルール集合> <台本> --expand   (展開後の平らな台本を出す)");
    eprintln!("        sim <ルール集合> <台本> --from <開始局面>   (Entry::starts で登録した局面から始める)");
    eprintln!("        sim <ルール集合> --commands [--format jsonl]   (コマンドの一覧。jsonl なら JSON の1行)");
    eprintln!("ルール集合: {}", names.join(" / "));
    ExitCode::from(2)
}

/// コマンドライン引数を読んで実行する。
pub fn main(entries: &[Entry]) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    main_with(entries, &args)
}

/// 引数を与えて実行する(`main` の本体)。
pub fn main_with(entries: &[Entry], args: &[String]) -> ExitCode {
    let Some((name, rest)) = args.split_first() else {
        return usage(entries);
    };
    let Some(entry) = find(entries, name) else {
        eprintln!("ルール集合「{name}」は登録されていません");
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
    let source = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{path} を読めません: {e}");
            return ExitCode::FAILURE;
        }
    };
    if referee && role.is_some() {
        eprintln!("--as と --referee は一緒に使えません");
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
