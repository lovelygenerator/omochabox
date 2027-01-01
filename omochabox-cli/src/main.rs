//! `cargo omochabox`: メカニクスのカタログの検索・用語集・文書への用語リンク・足場の生成。

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use omochabox_cli::project::{self, Layout, Source};
use omochabox_cli::{find, json, scaffold, search, text, Glossary, Mechanic, CATALOG};

mod args;
mod files;

use args::Args;

const USAGE: &str = "使い方: cargo omochabox <コマンド>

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
";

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

/// 標準出力に出す。受け手が先に閉じた(`| head` など)のは正常な終わり方とみなす。
fn print_out(text: &str) -> ExitCode {
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
            eprintln!("標準出力に書けません: {e}");
            ExitCode::FAILURE
        }
        _ => ExitCode::SUCCESS,
    }
}

/// 1つのコマンドを実行し、標準出力に出す文字列を返す。
fn run(args: &[String]) -> Result<String, String> {
    let a = args::parse(args)?;
    let words: Vec<&str> = a.words.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] | ["help"] => Ok(USAGE.to_string()),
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
                format!("「{query}」に当てはまる項目はありません\n")
            } else {
                mechanics(&found, a.flag("--json"))
            })
        }
        ["pattern", "show", id] => {
            a.only(&["--json"])?;
            let m = find(id)
                .ok_or_else(|| format!("カタログに「{id}」はありません(pattern list で一覧)"))?;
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
        _ => Err(format!("知らないコマンドです\n\n{USAGE}")),
    }
}

/// 項目の一覧(`--json` なら1行の JSON)。
fn mechanics(ms: &[&Mechanic], as_json: bool) -> String {
    if as_json {
        json::mechanics(ms) + "\n"
    } else {
        text::mechanics(ms)
    }
}

/// 文書の用語集の表を先に、カタログの用語を後に読む(同じ名前は文書が勝つ)。
fn glossary(paths: &[&str]) -> Result<Glossary, String> {
    let mut g = Glossary::new();
    for p in paths {
        g.add_markdown(&files::read(Path::new(p))?, p);
    }
    g.add_builtin();
    Ok(g)
}

/// `annotate`: 文書ごとに用語のリンクを付ける。`write` ならその文書を書き換え、そうでなければ結果を返す。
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
            out += &format!("{path}: 変わりません\n");
        } else {
            files::write(Path::new(path), &after)?;
            out += &format!("{path}: 用語のリンクを付けました\n");
        }
    }
    Ok(out)
}

/// `pattern apply`: 足場を生成して置き、モジュールと CLI の登録表に足す。
fn apply(id: &str, a: &Args) -> Result<String, String> {
    let name = a.value("--name").ok_or("--name <名前> が要ります")?;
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
    let m = find(id).expect("generate が確かめた");
    out += &match &layout {
        Layout::Workspace(rules) => {
            let sim = files::package_name(&dir.join("sim")).unwrap_or_else(|_| "<sim>".into());
            format!(
                "生成した後に:\n  1. cargo test -p {rules} --test {name}\n  2. cargo run -p {sim} -- {name} scenarios/{name}/{name}.scn でログを読む\n  3. 意図どおりなら BLESS=1 cargo test -p {sim} --test scenarios で期待ログを作る\n  ルールの説明: cargo omochabox pattern show {}\n",
                m.id
            )
        }
        Layout::Crate(_) => scaffold::next_steps(m, name),
    };
    Ok(out)
}

/// `--param 名=値` の並びを読む。
fn params(args: &[&str]) -> Result<Vec<(String, String)>, String> {
    args.iter()
        .map(|p| {
            p.split_once('=')
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .ok_or_else(|| format!("--param {p} は 名=値 の形にしてください"))
        })
        .collect()
}

/// 生成したモジュールを `lib.rs` に、ワークスペースなら CLI の登録表にも足す。足したことの報告を返す。
/// `lib.rs`・登録表のファイルがなければ何もしない。
fn register(dir: &Path, layout: &Layout, name: &str) -> Result<String, String> {
    let mut out = String::new();
    let lib = dir.join(layout.lib_rs());
    if let Ok(text) = std::fs::read_to_string(&lib) {
        if let Some(done) = project::add_module(&text, name) {
            files::write(&lib, &done)?;
            out += &format!("追記: {}(pub mod {name};)\n", lib.display());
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
                out += &format!("追記: {}(ルール集合 {name})\n", sim.display());
            }
            None => {
                out += &format!(
                    "{} の登録表に目印 `{}` がないか、{name} はもうあるので足していません\n",
                    sim.display(),
                    project::ENTRIES_MARK
                );
            }
        }
    }
    Ok(out)
}

/// `dir` が `new` で作ったワークスペース(`rules/Cargo.toml` と `sim/Cargo.toml` がある)か、ルールのクレート1つか。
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

/// `new`: ゲームのワークスペースを作る。
fn new(dir: &str, path: Option<&str>) -> Result<String, String> {
    let root = PathBuf::from(dir);
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("{dir} から名前を取れません"))?
        .to_string();
    if !project::is_project_name(&name) {
        return Err(format!(
            "名前「{name}」は使えません(英小文字で始まり、英小文字・数字・_・- だけ)"
        ));
    }
    let source = match path {
        Some(p) => {
            let p = std::fs::canonicalize(p).map_err(|e| format!("{p} がありません: {e}"))?;
            Source::Path(p.display().to_string())
        }
        None => Source::same_as_tool(),
    };
    let files = project::new_project(&name, &source);
    files::refuse_existing(&root, &files)?;
    let mut out = files::write_all(&root, &files)?;
    out += &format!(
        "作りました: {dir}\n次に:\n  1. cd {dir}\n  2. cargo omochabox pattern search <目的> で足場を探し、pattern apply <id> --name <名前> で足す\n  3. cargo test\n  AI と作るなら CLAUDE.md の「このゲームについて」を埋め、SPEC.md に設計を書かせる\n"
    );
    Ok(out)
}
