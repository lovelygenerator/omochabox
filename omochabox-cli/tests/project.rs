//! ゲームのワークスペースの雛形と、足場の置き場所・登録。

use std::path::PathBuf;

use omochabox_cli::project::{self, Layout, Source};
use omochabox_cli::scaffold;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn 雛形の写しは文書の雛形と同じ() {
    if !repo().join("docs/templates").exists() {
        return; // crates.io から取ったときは文書がない
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("templates/new");
    for (copy, original) in [
        ("instructions.md", "docs/templates/GAME_CLAUDE.md"),
        ("SPEC.md", "docs/templates/GAME_SPEC.md"),
        (
            "clippy.toml",
            "examples/tips/clippy-determinism/clippy.toml",
        ),
    ] {
        assert_eq!(
            std::fs::read_to_string(dir.join(copy)).unwrap(),
            std::fs::read_to_string(repo().join(original)).unwrap(),
            "templates/new/{copy} が {original} と違う(コピーし直す)"
        );
    }
}

#[test]
fn ワークスペースの名前を当てて雛形を作る() {
    let files = project::new_project("my-game", &Source::Version("0.1".into()));
    let get = |p: &str| {
        &files
            .iter()
            .find(|f| f.path == p)
            .unwrap_or_else(|| panic!("{p} がない"))
            .body
    };
    assert!(get("Cargo.toml").contains("omochabox = \"0.1\""));
    assert!(get("rules/Cargo.toml").contains("name = \"my_game_rules\""));
    assert!(get("sim/src/main.rs").contains("my_game_sim::ENTRIES"));
    assert!(get("rules/src/lib.rs").contains(project::MODULES_MARK));
    assert!(get("sim/src/lib.rs").contains(project::ENTRIES_MARK));
    let claude = get("CLAUDE.md");
    assert!(
        claude.starts_with("# my-game 開発規約"),
        "雛形の使い方の注釈は消す"
    );
    assert!(!claude.contains("<ゲーム名>") && !claude.contains("<sim のクレート名>"));
    assert!(claude.contains("my_game_rules::rules::Rules"));
    let path = project::new_project("g", &Source::Path("/src/omochabox/".into()));
    assert!(path[0]
        .body
        .contains("omochabox-runtime = { path = \"/src/omochabox/omochabox-runtime\" }"));
}

#[test]
fn ワークスペースの名前は英小文字で始まる() {
    for ok in ["a", "my-game", "my_game2"] {
        assert!(project::is_project_name(ok), "{ok}");
    }
    for bad in ["", "MyGame", "1game", "-a", "ゲーム", "a b"] {
        assert!(!project::is_project_name(bad), "{bad}");
    }
}

#[test]
fn ワークスペースでは足場をルールのクレートと台本のディレクトリに置く() {
    let layout = Layout::Workspace("my_game_rules".into());
    let files = scaffold::generate("cooldown", "turret", layout.crate_name(), &[]).unwrap();
    let placed = layout.place(files, "turret");
    let paths: Vec<&str> = placed.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "rules/src/turret.rs",
            "rules/tests/turret.rs",
            "scenarios/turret/turret.scn"
        ]
    );
    assert!(placed[1]
        .body
        .contains("include_str!(\"../../scenarios/turret/turret.scn\")"));
    assert!(placed[1].body.contains("use my_game_rules::turret::"));
    // クレート1つなら生成したまま
    let single = Layout::Crate("c".into());
    let files = scaffold::generate("cooldown", "turret", "c", &[]).unwrap();
    assert_eq!(single.place(files.clone(), "turret"), files);
}

#[test]
fn モジュールは名前の順に足し二度は足さない() {
    let lib = format!(
        "//! doc\n\npub mod door;\npub mod turret;\n{}\n",
        project::MODULES_MARK
    );
    let added = project::add_module(&lib, "purse").unwrap();
    assert_eq!(
        added,
        format!(
            "//! doc\n\npub mod door;\npub mod purse;\npub mod turret;\n{}\n",
            project::MODULES_MARK
        )
    );
    assert_eq!(project::add_module(&added, "purse"), None);
    // 目印がなければ末尾に
    assert_eq!(
        project::add_module("pub mod a;", "b").unwrap(),
        "pub mod a;\npub mod b;\n"
    );
}

#[test]
fn 登録表には目印の前に足し二度は足さない() {
    let lib = format!(
        "pub const ENTRIES: &[Entry] = &[\n    {}\n];\n",
        project::ENTRIES_MARK
    );
    let added = project::add_entry(&lib, "g_rules", "door").unwrap();
    assert!(added.contains(
        "    Entry::new::<omochabox_runtime::DebugText<g_rules::door::rules::Rules>>(\"door\"),\n    // omochabox: entries"
    ));
    assert_eq!(project::add_entry(&added, "g_rules", "door"), None);
    assert_eq!(
        project::add_entry("const X: () = ();\n", "g_rules", "door"),
        None
    );
}

#[test]
fn cargo_toml_の_package_の名前を読む() {
    let toml = "[workspace]\nname = \"x\"\n\n[package]\nversion = \"0.1.0\"\nname = \"my-game\"\n\n[dependencies]\nname = \"y\"\n";
    assert_eq!(project::package_name(toml), Some("my-game".to_string()));
    assert_eq!(project::package_name("[workspace]\nmembers = []\n"), None);
}

#[test]
fn windows_の場所も_toml_で読める形にする() {
    for (path, expected) in [
        (
            r"\\?\C:\work\omochabox",
            "C:/work/omochabox/omochabox-runtime",
        ),
        (
            r"\\?\UNC\srv\share\omochabox",
            "//srv/share/omochabox/omochabox-runtime",
        ),
        (r"C:\work\omochabox\", "C:/work/omochabox/omochabox-runtime"),
        (
            "/home/me/omochabox/",
            "/home/me/omochabox/omochabox-runtime",
        ),
        // Unix の名前の中の `\` と `"` は TOML のエスケープにする
        (r#"/home/a\b"c"#, r#"/home/a\\b\"c/omochabox-runtime"#),
    ] {
        let files = project::new_project("my-game", &Source::Path(path.into()));
        let cargo = &files.iter().find(|f| f.path == "Cargo.toml").unwrap().body;
        assert!(
            cargo.contains(&format!("omochabox-runtime = {{ path = \"{expected}\" }}")),
            "{cargo}"
        );
    }
}

#[test]
fn コメントのついた_cargo_toml_からも名前を読む() {
    let toml = "[package] # ルール\nname = \"my_rules\" # 名前\n";
    assert_eq!(project::package_name(toml).as_deref(), Some("my_rules"));
    assert_eq!(
        project::package_name("[package]\nname = 'my_rules'\n").as_deref(),
        Some("my_rules")
    );
}

#[test]
fn 先頭に_bom_のある_cargo_toml_からも名前を読む() {
    let toml = "\u{feff}[package]\r\nname = \"my_rules\"\r\n";
    assert_eq!(project::package_name(toml).as_deref(), Some("my_rules"));
}
