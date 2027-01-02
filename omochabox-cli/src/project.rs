//! The template of a game workspace (`cargo omochabox new`), and where scaffolds go and are registered.
//!
//! The workspace has the layout described in the instructions template of omochabox (`CLAUDE.md`):
//!
//! ```text
//! Cargo.toml          the workspace (sets the versions of omochabox and omochabox-runtime)
//! CLAUDE.md           instructions for AI (the template of omochabox)
//! SPEC.md             the template of a design document
//! rules/              the crate of the rules, <name>_rules; depends only on omochabox
//! sim/                the crate of the display wording and the CLI, <name>_sim (the list ENTRIES)
//! scenarios/<set>/    scripts and expected logs
//! ```
//!
//! With `pattern apply` in this workspace, the rules go to `rules/` and the script to `scenarios/<name>/`, and one line is
//! added to `rules/src/lib.rs` (`pub mod`) and to the entries of `sim/src/lib.rs`, each before the line with the mark.

use crate::lang::tr;
use crate::scaffold::{render, File};

/// The line that marks where modules are added in `rules/src/lib.rs`.
pub const MODULES_MARK: &str = "// omochabox: modules";
/// The line that marks where entries are added in `sim/src/lib.rs`.
pub const ENTRIES_MARK: &str = "// omochabox: entries";

/// Where to get the omochabox crates from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Source {
    /// A version on crates.io (such as `"0.1"`)
    Version(String),
    /// The path of the omochabox repository (to try an unreleased version)
    Path(String),
}

impl Source {
    /// The same version as this tool (`"0.1"` for `0.1.x`).
    pub fn same_as_tool() -> Source {
        let v = env!("CARGO_PKG_VERSION");
        let minor: Vec<&str> = v.split('.').take(2).collect();
        Source::Version(minor.join("."))
    }

    fn dependency(&self, krate: &str) -> String {
        match self {
            Source::Version(v) => format!("{krate} = \"{v}\""),
            Source::Path(p) => {
                format!("{krate} = {{ path = \"{}/{krate}\" }}", toml_path(p))
            }
        }
    }
}

/// Turns a path into a form that fits in a string of `Cargo.toml` (without a trailing separator).
/// On Windows, separators become `/` and the `\\?\` added by `canonicalize` is removed.
fn toml_path(path: &str) -> String {
    let drive = path.as_bytes().get(1) == Some(&b':');
    if !drive && !path.starts_with(r"\\") {
        let escaped = path.replace('\\', r"\\").replace('"', "\\\"");
        return escaped.trim_end_matches('/').to_string();
    }
    let path = match path.strip_prefix(r"\\?\") {
        Some(rest) => match rest.strip_prefix(r"UNC\") {
            Some(share) => format!("//{share}"),
            None => rest.to_string(),
        },
        None => path.to_string(),
    };
    path.replace('\\', "/").trim_end_matches('/').to_string()
}

/// Whether it can be the name of a workspace (starts with a lowercase letter; only lowercase letters, digits, `_` and
/// `-`).
pub fn is_project_name(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-'))
}

/// The name of the rules crate (`my-game` → `my_game_rules`).
pub fn rules_crate(name: &str) -> String {
    format!("{}_rules", name.replace('-', "_"))
}

/// The name of the display and CLI crate (`my-game` → `my_game_sim`).
pub fn sim_crate(name: &str) -> String {
    format!("{}_sim", name.replace('-', "_"))
}

/// How a template file is made.
enum Body {
    /// Placed as is
    Copy(&'static str),
    /// Placed after replacing each `{{name}}`
    Render(&'static str),
    /// The instructions for AI: the notes on how to use the template are removed, and names go into the places of the form
    /// `<…>` (it is the same file as `docs/templates/GAME_CLAUDE.md`, which users copy by hand, so the places look different;
    /// the template is named `instructions.md` so that git settings that ignore `CLAUDE.md` do not drop it)
    Instructions(&'static str),
}

macro_rules! template {
    ($file:literal) => {
        include_str!(concat!("../templates/new/", $file))
    };
}

/// The files of the workspace (where they go and how they are made, in the order of generation).
const FILES: &[(&str, Body)] = &[
    (
        "Cargo.toml",
        Body::Render(template!("workspace.Cargo.toml")),
    ),
    (".gitignore", Body::Copy(template!("gitignore"))),
    (
        "CLAUDE.md",
        Body::Instructions(template!("instructions.md")),
    ),
    ("SPEC.md", Body::Copy(template!("SPEC.md"))),
    (
        "rules/Cargo.toml",
        Body::Render(template!("rules.Cargo.toml")),
    ),
    ("rules/clippy.toml", Body::Copy(template!("clippy.toml"))),
    ("rules/src/lib.rs", Body::Render(template!("rules.lib.rs"))),
    ("sim/Cargo.toml", Body::Render(template!("sim.Cargo.toml"))),
    ("sim/src/lib.rs", Body::Render(template!("sim.lib.rs"))),
    ("sim/src/main.rs", Body::Render(template!("sim.main.rs"))),
    (
        "sim/tests/scenarios.rs",
        Body::Render(template!("sim.scenarios.rs")),
    ),
    (
        "scenarios/README.md",
        Body::Render(template!("scenarios.README.md")),
    ),
];

/// Removes the HTML comment at the start of a template (how to use the template).
fn strip_usage(template: &str) -> &str {
    match template.strip_prefix("<!--") {
        Some(rest) => rest
            .split_once("-->")
            .map_or(template, |(_, body)| body.trim_start_matches('\n')),
        None => template,
    }
}

/// Makes the template of a workspace, without writing anything. `name` is the name of the workspace.
///
/// # Panics
///
/// If `name` does not satisfy [`is_project_name`] (the caller checks it).
pub fn new_project(name: &str, source: &Source) -> Vec<File> {
    assert!(
        is_project_name(name),
        "{}",
        tr!("this name cannot be used: {name}", "使えない名前: {name}")
    );
    let rules = rules_crate(name);
    let sim = sim_crate(name);
    let values = [
        ("name", name.to_string()),
        ("rules", rules.clone()),
        ("sim", sim.clone()),
        ("omochabox", source.dependency("omochabox")),
        ("omochabox_runtime", source.dependency("omochabox-runtime")),
        ("modules_mark", MODULES_MARK.to_string()),
        ("entries_mark", ENTRIES_MARK.to_string()),
    ];
    FILES
        .iter()
        .map(|(path, body)| File {
            path: (*path).to_string(),
            body: match body {
                Body::Copy(text) => (*text).to_string(),
                Body::Render(template) => render(template, &values),
                Body::Instructions(template) => strip_usage(template)
                    .replace("<ゲーム名>", name)
                    .replace("<sim のクレート名>", &sim)
                    .replace("my_rules", &rules),
            },
        })
        .collect()
}

/// The shape of the crate a scaffold goes into.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Layout {
    /// A workspace made with `new` (`rules/` and `sim/`), with the name of the rules crate
    Workspace(String),
    /// A single crate of rules (the scaffold goes under `src/`), with the name of the crate
    Crate(String),
}

impl Layout {
    /// The name of the crate that the tests `use`.
    pub fn crate_name(&self) -> &str {
        match self {
            Layout::Workspace(c) | Layout::Crate(c) => c,
        }
    }

    /// Moves the files of a scaffold (paths relative to the crate) to their places in this layout.
    pub fn place(&self, files: Vec<File>, name: &str) -> Vec<File> {
        match self {
            Layout::Crate(_) => files,
            Layout::Workspace(_) => files
                .into_iter()
                .map(|f| {
                    let path = if f.path.starts_with("scenarios/") {
                        format!("scenarios/{name}/{name}.scn")
                    } else {
                        format!("rules/{}", f.path)
                    };
                    // テストが読む台本の場所も合わせる(rules/tests/ から見た相対パス)
                    let body = f.body.replace(
                        &format!("\"../scenarios/{name}.scn\""),
                        &format!("\"../../scenarios/{name}/{name}.scn\""),
                    );
                    File { path, body }
                })
                .collect(),
        }
    }

    /// The path of the `lib.rs` that modules are added to.
    pub fn lib_rs(&self) -> &'static str {
        match self {
            Layout::Workspace(_) => "rules/src/lib.rs",
            Layout::Crate(_) => "src/lib.rs",
        }
    }
}

/// The contents of `lib.rs` with `pub mod name;` added, or `None` if it is already there. It goes before the line with the
/// mark, or at the end if there is no mark.
pub fn add_module(lib_rs: &str, name: &str) -> Option<String> {
    let line = format!("pub mod {name};");
    if lib_rs.lines().any(|l| l.trim() == line) {
        return None;
    }
    let mut lines: Vec<&str> = lib_rs.lines().collect();
    let Some(mark) = lines.iter().position(|l| l.trim() == MODULES_MARK) else {
        return Some(insert_before_mark(lib_rs, MODULES_MARK, &line, ""));
    };
    // 目印の直前に並ぶ `pub mod …;` の中で、名前の順の位置に入れる(rustfmt が並べ替えない順)
    let mut at = mark;
    while at > 0 && is_mod_line(lines[at - 1]) && lines[at - 1] > line.as_str() {
        at -= 1;
    }
    lines.insert(at, &line);
    let mut out = lines.join("\n");
    if lib_rs.ends_with('\n') {
        out.push('\n');
    }
    Some(out)
}

fn is_mod_line(l: &str) -> bool {
    l.starts_with("pub mod ") && l.ends_with(';')
}

/// The entries of `sim/src/lib.rs` with a rule set added that is displayed with `DebugText`, or `None` if it is already
/// there or the line with the mark is missing.
pub fn add_entry(sim_lib: &str, rules: &str, name: &str) -> Option<String> {
    if !sim_lib.contains(ENTRIES_MARK) || sim_lib.contains(&format!("(\"{name}\")")) {
        return None;
    }
    let line = format!(
        "Entry::new::<omochabox_runtime::DebugText<{rules}::{name}::rules::Rules>>(\"{name}\"),"
    );
    Some(insert_before_mark(sim_lib, ENTRIES_MARK, &line, "    "))
}

fn insert_before_mark(text: &str, mark: &str, line: &str, indent: &str) -> String {
    let mut out = String::new();
    let mut done = false;
    for l in text.split_inclusive('\n') {
        if !done && l.trim() == mark {
            out += &format!("{indent}{line}\n");
            done = true;
        }
        out += l;
    }
    if !done {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out += &format!("{line}\n");
    }
    out
}

/// Reads the `name` of `[package]` from the contents of a `Cargo.toml`.
pub fn package_name(cargo_toml: &str) -> Option<String> {
    let mut in_package = false;
    for line in crate::without_bom(cargo_toml).lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_package = t.starts_with("[package]");
        } else if in_package {
            if let Some(value) = t
                .strip_prefix("name")
                .and_then(|v| v.trim_start().strip_prefix('='))
            {
                // 引用符の中だけを取る(後ろのコメントは読まない)
                let value = value.trim_start();
                let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
                return value[1..].split(quote).next().map(str::to_string);
            }
        }
    }
    None
}
