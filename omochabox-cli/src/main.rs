//! `cargo omochabox`: searches the catalog of mechanics, lists the glossary, links terms in documents and generates
//! scaffolds.

use crate::lang::{pick, tr};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use omochabox_cli::project::{self, Layout, Source};
use omochabox_cli::{find, json, scaffold, search, text, Glossary, Mechanic, CATALOG};

mod args;
mod files;
#[path = "lang.rs"]
mod lang;

use args::Args;

fn usage() -> &'static str {
    pick!(
        "usage: cargo omochabox <command>

  new <directory> [--omochabox-path <path of the omochabox repository>]
                                              create a game workspace (rules, sim, scripts, CLAUDE.md, SPEC.md)
  pattern list [--json]                       list the catalog
  pattern search <word>... [--json]           search by purpose, name or term
  pattern show <id> [--json]                  show the rules, terms, features, samples and scaffold parameters
  pattern apply <id> --name <name> [--param name=value]... [--dir <crate>] [--crate <name>] [--dry-run]
                                              generate rules, tests and a script from a scaffold, once
                                              (never overwrites; in a workspace made with `new`, it also adds
                                              the module to lib.rs and the rule set to the CLI)
  terms [--glossary <file.md>]... [--json]    the glossary (terms of the catalog and of the tables in your files)
  annotate <file.md>... [--glossary <file.md>]... [--all] [--write]
                                              link terms in documents to their descriptions and add a glossary
                                              section at the end (prints the result; --write changes the files)
",
        "使い方: cargo omochabox <コマンド>

  new <ディレクトリ> [--omochabox-path <omochabox のリポジトリ>]
                                              ゲームのワークスペース(rules・sim・台本・CLAUDE.md・SPEC.md)を作る
  pattern list [--json]                       カタログの一覧
  pattern search <語>... [--json]             目的・名前・用語から探す
  pattern show <id> [--json]                  ルールの説明・用語・使う機能・見本・足場の引数
  pattern apply <id> --name <名前> [--param 名=値]... [--dir <クレート>] [--crate <名前>] [--dry-run]
                                              足場からルール・テスト・台本を一度だけ生成する(上書きしない)
                                              new で作ったワークスペースなら、lib.rs と CLI の登録表にも足す
  terms [--glossary <文書.md>]... [--json]     用語集(カタログの用語と、文書の用語集の表)
  annotate <文書.md>... [--glossary <文書.md>]... [--all] [--write]
                                              文書の用語に説明へのリンクを付け、末尾に用語の節を付ける
                                              (既定は標準出力。--write でその文書を書き換える)
"
    )
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // `cargo omochabox …` から呼ばれると、最初の引数は `omochabox`
    if args.first().map(String::as_str) == Some("omochabox") {
        args.remove(0);
    }
    match run(&args) {
        Ok(out) => print_out(&out),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Writes to standard output. A reader that closes early (such as `| head`) counts as a normal end.
fn print_out(text: &str) -> ExitCode {
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
            eprintln!(
                "{}",
                tr!(
                    "cannot write to standard output: {e}",
                    "標準出力に書けません: {e}"
                )
            );
            ExitCode::FAILURE
        }
        _ => ExitCode::SUCCESS,
    }
}

/// Runs one command and returns the text for standard output.
fn run(args: &[String]) -> Result<String, String> {
    let a = args::parse(args)?;
    let words: Vec<&str> = a.words.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] | ["help"] => Ok(usage().to_string()),
        ["new", dir] => {
            a.only(&["--omochabox-path"])?;
            new(dir, a.value("--omochabox-path"))
        }
        ["pattern", "list"] => {
            a.only(&["--json"])?;
            let all: Vec<&Mechanic> = CATALOG.iter().collect();
            Ok(mechanics(&all, a.flag("--json")))
        }
        ["pattern", "search", query @ ..] if !query.is_empty() => {
            a.only(&["--json"])?;
            let query = query.join(" ");
            let found = search(&query);
            Ok(if found.is_empty() && !a.flag("--json") {
                tr!(
                    "no entry matches \"{query}\"\n",
                    "「{query}」に当てはまる項目はありません\n"
                )
            } else {
                mechanics(&found, a.flag("--json"))
            })
        }
        ["pattern", "show", id] => {
            a.only(&["--json"])?;
            let m = find(id).ok_or_else(|| {
                tr!(
                    "there is no `{id}` in the catalog (see: pattern list)",
                    "カタログに「{id}」はありません(pattern list で一覧)"
                )
            })?;
            Ok(if a.flag("--json") {
                json::mechanic(m) + "\n"
            } else {
                text::mechanic(m)
            })
        }
        ["pattern", "apply", id] => {
            a.only(&["--name", "--param", "--dir", "--crate", "--dry-run"])?;
            apply(id, &a)
        }
        ["terms"] => {
            a.only(&["--glossary", "--json"])?;
            let g = glossary(&a.all("--glossary"))?;
            Ok(if a.flag("--json") {
                json::entries(g.entries()) + "\n"
            } else {
                text::entries(g.entries())
            })
        }
        ["annotate", paths @ ..] if !paths.is_empty() => {
            a.only(&["--glossary", "--all", "--write"])?;
            let g = glossary(&a.all("--glossary"))?;
            annotate(&g, paths, a.flag("--all"), a.flag("--write"))
        }
        _ => Err(tr!(
            "unknown command\n\n{}",
            "知らないコマンドです\n\n{}",
            usage()
        )),
    }
}

/// A list of entries (one line of JSON with `--json`).
fn mechanics(ms: &[&Mechanic], as_json: bool) -> String {
    if as_json {
        json::mechanics(ms) + "\n"
    } else {
        text::mechanics(ms)
    }
}

/// Reads the glossary tables of documents first, then the terms of the catalog (for the same name, the document wins).
fn glossary(paths: &[&str]) -> Result<Glossary, String> {
    let mut g = Glossary::new();
    for p in paths {
        g.add_markdown(&files::read(Path::new(p))?, p);
    }
    g.add_builtin();
    Ok(g)
}

/// `annotate`: links the terms in each document. With `write` it changes the file, otherwise it returns the result.
fn annotate(g: &Glossary, paths: &[&str], all: bool, write: bool) -> Result<String, String> {
    let mut out = String::new();
    for path in paths {
        let before = files::read(Path::new(path))?;
        let after = g.annotate(&before, all);
        if !write {
            // 文書が1つならそのまま、複数なら見出しで区切る
            if paths.len() > 1 {
                out += &format!("===== {path}\n");
            }
            out += &after;
        } else if after == before {
            out += &tr!("{path}: unchanged\n", "{path}: 変わりません\n");
        } else {
            files::write(Path::new(path), &after)?;
            out += &tr!(
                "{path}: linked the terms\n",
                "{path}: 用語のリンクを付けました\n"
            );
        }
    }
    Ok(out)
}

/// `pattern apply`: generates a scaffold, puts it in place, and adds it to the modules and to the entries of the CLI.
fn apply(id: &str, a: &Args) -> Result<String, String> {
    let name = a.value("--name").ok_or(pick!(
        "--name <name> is required",
        "--name <名前> が要ります"
    ))?;
    let dir = PathBuf::from(a.value("--dir").unwrap_or("."));
    let layout = layout(&dir, a.value("--crate"))?;
    let params = params(&a.all("--param"))?;
    let files =
        scaffold::generate(id, name, layout.crate_name(), &params).map_err(|e| e.to_string())?;
    let files = layout.place(files, name);
    files::refuse_existing(&dir, &files)?;
    if a.flag("--dry-run") {
        return Ok(files
            .iter()
            .map(|f| format!("===== {}\n{}\n", f.path, f.body))
            .collect());
    }
    let mut out = files::write_all(&dir, &files)?;
    out += &register(&dir, &layout, name)?;
    let m = find(id).expect("generate has checked it");
    out += &match &layout {
        Layout::Workspace(rules) => {
            let sim = files::package_name(&dir.join("sim")).unwrap_or_else(|_| "<sim>".into());
            tr!(
                "next:\n  1. cargo test -p {rules} --test {name}\n  2. cargo run -p {sim} -- {name} scenarios/{name}/{name}.scn and read the log\n  3. if it is what you intended, make the expected log with BLESS=1 cargo test -p {sim} --test scenarios\n  the rules in words: cargo omochabox pattern show {}\n", "生成した後に:\n  1. cargo test -p {rules} --test {name}\n  2. cargo run -p {sim} -- {name} scenarios/{name}/{name}.scn でログを読む\n  3. 意図どおりなら BLESS=1 cargo test -p {sim} --test scenarios で期待ログを作る\n  ルールの説明: cargo omochabox pattern show {}\n",
                m.id
            )
        }
        Layout::Crate(_) => scaffold::next_steps(m, name),
    };
    Ok(out)
}

/// Reads a list of `--param name=value`.
fn params(args: &[&str]) -> Result<Vec<(String, String)>, String> {
    args.iter()
        .map(|p| {
            p.split_once('=')
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .ok_or_else(|| {
                    tr!(
                        "--param {p} must have the form name=value",
                        "--param {p} は 名=値 の形にしてください"
                    )
                })
        })
        .collect()
}

/// Adds the generated module to `lib.rs` and, in a workspace, to the entries of the CLI. Returns a report of what was
/// added. Does nothing if `lib.rs` or the file of the entries does not exist.
fn register(dir: &Path, layout: &Layout, name: &str) -> Result<String, String> {
    let mut out = String::new();
    let lib = dir.join(layout.lib_rs());
    if let Ok(text) = std::fs::read_to_string(&lib) {
        if let Some(done) = project::add_module(&text, name) {
            files::write(&lib, &done)?;
            out += &tr!(
                "added: {} (pub mod {name};)\n",
                "追記: {}(pub mod {name};)\n",
                lib.display()
            );
        }
    }
    let Layout::Workspace(rules) = layout else {
        return Ok(out);
    };
    let sim = dir.join("sim/src/lib.rs");
    if let Ok(text) = std::fs::read_to_string(&sim) {
        match project::add_entry(&text, &rules.replace('-', "_"), name) {
            Some(done) => {
                files::write(&sim, &done)?;
                out += &tr!(
                    "added: {} (rule set {name})\n",
                    "追記: {}(ルール集合 {name})\n",
                    sim.display()
                );
            }
            None => {
                out += &tr!(
                    "not added to {}: the mark `{}` is missing, or {name} is already there\n",
                    "{} の登録表に目印 `{}` がないか、{name} はもうあるので足していません\n",
                    sim.display(),
                    project::ENTRIES_MARK
                );
            }
        }
    }
    Ok(out)
}

/// Decides whether `dir` is a workspace made with `new` (it has `rules/Cargo.toml` and `sim/Cargo.toml`) or a single crate
/// of rules.
fn layout(dir: &Path, krate: Option<&str>) -> Result<Layout, String> {
    let workspace = dir.join("rules/Cargo.toml").is_file() && dir.join("sim/Cargo.toml").is_file();
    let name = match (krate, workspace) {
        (Some(k), _) => k.to_string(),
        (None, true) => files::package_name(&dir.join("rules"))?,
        (None, false) => files::package_name(dir)?,
    };
    Ok(if workspace {
        Layout::Workspace(name)
    } else {
        Layout::Crate(name)
    })
}

/// `new`: creates a game workspace.
fn new(dir: &str, path: Option<&str>) -> Result<String, String> {
    let root = PathBuf::from(dir);
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| {
            tr!(
                "cannot take a name from {dir}",
                "{dir} から名前を取れません"
            )
        })?
        .to_string();
    if !project::is_project_name(&name) {
        return Err(tr!(
            "the name `{name}` cannot be used (start with a lowercase letter; only lowercase letters, digits, _ and -)", "名前「{name}」は使えません(英小文字で始まり、英小文字・数字・_・- だけ)"
        ));
    }
    let source = match path {
        Some(p) => {
            let p = std::fs::canonicalize(p)
                .map_err(|e| tr!("{p} does not exist: {e}", "{p} がありません: {e}"))?;
            Source::Path(p.display().to_string())
        }
        None => Source::same_as_tool(),
    };
    let files = project::new_project(&name, &source);
    files::refuse_existing(&root, &files)?;
    let mut out = files::write_all(&root, &files)?;
    out += &tr!(
        "created: {dir}\nnext:\n  1. cd {dir}\n  2. find a scaffold with cargo omochabox pattern search <purpose> and add it with pattern apply <id> --name <name>\n  3. cargo test\n  to build the game with AI, fill in the section about your game in CLAUDE.md and let it write the design in SPEC.md\n", "作りました: {dir}\n次に:\n  1. cd {dir}\n  2. cargo omochabox pattern search <目的> で足場を探し、pattern apply <id> --name <名前> で足す\n  3. cargo test\n  AI と作るなら CLAUDE.md の「このゲームについて」を埋め、SPEC.md に設計を書かせる\n"
    );
    Ok(out)
}
