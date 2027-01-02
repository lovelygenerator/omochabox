//! ルールのファイルの純粋さを、ソースの検査で強制する。
//!
//! 対象: `examples/tips/*`・`examples/tutorial/*`・`examples/game/<ジャンル>/*` と `examples/misc/patterns` の各クレートの `src/**/*.rs`。
//! ただし表示と起動のファイル(`main.rs`・`narration.rs`)は除く。これらは runtime を使ってよい。
//! 禁止するもの: runtime・描画・入力・音のクレート、反復順や時刻で結果が変わりうる型・関数、
//! ファイル・ネットワーク・スレッドの標準ライブラリ。
//! 追加で、各クレートの `[dependencies]`・`[dev-dependencies]` は `omochabox`・`omochabox-runtime`・`omochabox-kit`・`omochabox-bot` だけに限る
//! (足すときは理由を記録して、このテストの `ALLOWED_DEPS` を更新する)。

use std::fs;
use std::path::{Path, PathBuf};

/// ルールのファイルに現れてはいけない語。
const FORBIDDEN: &[&str] = &[
    "omochabox_runtime",
    "macroquad",
    "HashMap",
    "HashSet",
    "Instant",
    "SystemTime",
    "std::fs",
    "std::net",
    "std::thread",
    "std::env",
];

/// 検査から外すファイル名(表示と起動)。
const EXEMPT: &[&str] = &["main.rs", "narration.rs"];

/// クレートの `[dependencies]` に書いてよい名前。
const ALLOWED_DEPS: &[&str] = &[
    "omochabox",
    "omochabox-runtime",
    "omochabox-kit",
    "omochabox-bot",
];

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `examples/tips/*` と `examples/game/<ジャンル>/*` のクレートのディレクトリ。
fn item_crates() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    // (グループ, 深さ): tips・tutorial は1段、game はジャンルの下の2段
    for (group, depth) in [("tips", 1), ("game", 2), ("tutorial", 1)] {
        collect_crates(&examples_dir().join(group), depth, &mut dirs);
    }
    // カタログの足場の生成物(ルールのファイルと同じ規約に従う)
    let patterns = examples_dir().join("misc/patterns");
    if patterns.join("Cargo.toml").is_file() {
        dirs.push(patterns);
    }
    dirs.sort();
    dirs
}

fn collect_crates(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if depth == 1 {
            if path.join("Cargo.toml").is_file() {
                out.push(path);
            }
        } else {
            collect_crates(&path, depth - 1, out);
        }
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn 検査の対象が見つかる() {
    assert!(
        item_crates().len() >= 3,
        "tips・game のクレートが見つかりません: {:?}",
        item_crates()
    );
}

#[test]
fn ルールのファイルはruntimeや描画に依存せず決定論を壊す語を含まない() {
    let mut violations = Vec::new();
    for krate in item_crates() {
        let mut files = Vec::new();
        rust_files(&krate.join("src"), &mut files);
        for file in files {
            let name = file.file_name().unwrap().to_string_lossy().to_string();
            if EXEMPT.contains(&name.as_str()) {
                continue;
            }
            let text = fs::read_to_string(&file).unwrap();
            for (i, line) in text.lines().enumerate() {
                if line.trim_start().starts_with("//") {
                    continue; // コメントは対象外(禁止の説明を書いてよい)
                }
                for word in FORBIDDEN {
                    if line.contains(word) {
                        violations.push(format!("{}:{}: {word}", file.display(), i + 1));
                    }
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "ルールのファイルに禁止された語があります:\n{}",
        violations.join("\n")
    );
}

#[test]
fn クレートの依存は許可された名前だけ() {
    let mut violations = Vec::new();
    for krate in item_crates() {
        let manifest = krate.join("Cargo.toml");
        let text = fs::read_to_string(&manifest).unwrap();
        let mut in_deps = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                in_deps = line == "[dependencies]" || line == "[dev-dependencies]";
                continue;
            }
            if !in_deps || line.is_empty() || line.starts_with('#') {
                continue;
            }
            let name = line.split(['=', '.']).next().unwrap().trim();
            if !ALLOWED_DEPS.contains(&name) {
                violations.push(format!("{}: {name}", manifest.display()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "許可されていない依存があります(理由を記録してから ALLOWED_DEPS を更新):\n{}",
        violations.join("\n")
    );
}
