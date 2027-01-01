//! ゲームのワークスペースの雛形(`cargo omochabox new`)と、足場の置き場所・登録。
//!
//! 作るワークスペースは omochabox の指示書の雛形(`CLAUDE.md`)の「構成」と同じ形:
//!
//! ```text
//! Cargo.toml          workspace(omochabox と omochabox-runtime の版をここで決める)
//! CLAUDE.md           AI 向けの指示書(omochabox の雛形)
//! SPEC.md             設計書の雛形
//! rules/              ルールのクレート <名前>_rules。依存は omochabox だけ
//! sim/                表示文言と CLI のクレート <名前>_sim(登録表 ENTRIES)
//! scenarios/<集合>/   台本と期待ログ
//! ```
//!
//! このワークスペースで `pattern apply` を使うと、ルールは `rules/` に、台本は `scenarios/<名前>/` に置き、
//! `rules/src/lib.rs` の `pub mod` と `sim/src/lib.rs` の登録表に1行ずつ足す(どちらも目印の行の前)。

use crate::scaffold::{render, File};

/// `rules/src/lib.rs` の、モジュールを足す目印の行。
pub const MODULES_MARK: &str = "// omochabox: modules";
/// `sim/src/lib.rs` の、登録表に足す目印の行。
pub const ENTRIES_MARK: &str = "// omochabox: entries";

/// omochabox のクレートをどこから取るか。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Source {
    /// crates.io の版(`"0.1"` など)
    Version(String),
    /// omochabox のリポジトリの場所(公開前の版を試すとき)
    Path(String),
}

impl Source {
    /// このツールと同じ版(`0.1.x` なら `"0.1"`)。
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

/// 場所を `Cargo.toml` の文字列に書ける形にする(末尾の区切りは除く)。
/// Windows の場所は区切りを `/` にし、`canonicalize` が付ける `\\?\` を外す。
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

/// ワークスペースの名前に使えるか(英小文字で始まり、英小文字・数字・`_`・`-`)。
pub fn is_project_name(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-'))
}

/// ルールのクレートの名前(`my-game` → `my_game_rules`)。
pub fn rules_crate(name: &str) -> String {
    format!("{}_rules", name.replace('-', "_"))
}

/// 表示と CLI のクレートの名前(`my-game` → `my_game_sim`)。
pub fn sim_crate(name: &str) -> String {
    format!("{}_sim", name.replace('-', "_"))
}

/// 雛形のファイルの作り方。
enum Body {
    /// そのまま置く
    Copy(&'static str),
    /// `{{名前}}` を置き換えて置く
    Render(&'static str),
    /// AI 向けの指示書: 使い方の注釈を除き、`<…>` の形の置き場所に名前を当てる
    /// (利用者が手で写す雛形 `docs/templates/GAME_CLAUDE.md` と同じファイルなので、置き場所の形が違う。
    /// 雛形のファイル名を `instructions.md` にするのは、`CLAUDE.md` を無視する git の設定でも落ちないように)
    Instructions(&'static str),
}

macro_rules! template {
    ($file:literal) => {
        include_str!(concat!("../templates/new/", $file))
    };
}

/// ワークスペースのファイル(置き場所と作り方。生成する順)。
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

/// 雛形の先頭の HTML コメント(雛形の使い方の説明)を除く。
fn strip_usage(template: &str) -> &str {
    match template.strip_prefix("<!--") {
        Some(rest) => rest
            .split_once("-->")
            .map_or(template, |(_, body)| body.trim_start_matches('\n')),
        None => template,
    }
}

/// ワークスペースの雛形を作る(書き込みはしない)。`name` はワークスペースの名前。
///
/// # Panics
///
/// `name` が [`is_project_name`] でないとき(呼ぶ側で確かめる)。
pub fn new_project(name: &str, source: &Source) -> Vec<File> {
    assert!(is_project_name(name), "使えない名前: {name}");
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

/// 足場を置くクレートの形。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Layout {
    /// `new` で作ったワークスペース(`rules/` と `sim/`)。中身はルールのクレートの名前
    Workspace(String),
    /// ルールのクレート1つ(`src/` の下に置く)。中身はクレートの名前
    Crate(String),
}

impl Layout {
    /// テストが `use` するクレートの名前。
    pub fn crate_name(&self) -> &str {
        match self {
            Layout::Workspace(c) | Layout::Crate(c) => c,
        }
    }

    /// 足場の生成物(クレートからの相対パス)を、この形での置き場所にする。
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

    /// モジュールを足す `lib.rs` の場所。
    pub fn lib_rs(&self) -> &'static str {
        match self {
            Layout::Workspace(_) => "rules/src/lib.rs",
            Layout::Crate(_) => "src/lib.rs",
        }
    }
}

/// `lib.rs` に `pub mod name;` を足した中身。もうあれば `None`。目印の行があればその前、なければ末尾に足す。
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

/// `sim/src/lib.rs` の登録表に、`DebugText` で表示するルール集合を足した中身。
/// もうあるか、目印の行がなければ `None`。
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

/// `Cargo.toml` の中身から `[package]` の `name` を読む。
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
