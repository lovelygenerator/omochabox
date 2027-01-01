//! カタログ・用語集・文書への用語リンク・足場の生成。

use std::collections::BTreeSet;
use std::path::PathBuf;

use omochabox_cli::scaffold::{self, Error};
use omochabox_cli::{find, json, search, Glossary, Kind, CATALOG};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn 項目の識別子と用語の名前は重ならない() {
    let mut ids = BTreeSet::new();
    let mut terms = BTreeSet::new();
    for m in CATALOG {
        assert!(ids.insert(m.id), "識別子 {} が重なる", m.id);
        assert!(
            !m.rules.is_empty() && !m.terms.is_empty(),
            "{} にルールと用語がある",
            m.id
        );
        assert_eq!(
            m.kind == Kind::Pattern,
            !m.params.is_empty(),
            "{}: 足場だけが引数を持つ",
            m.id
        );
        for t in m.terms {
            assert!(terms.insert(t.name), "用語 {} が重なる", t.name);
        }
    }
}

#[test]
fn 見本のありかはリポジトリにある() {
    if !repo().join("examples").exists() {
        return; // crates.io から取ったときは見本がない
    }
    for m in CATALOG {
        for s in m.see {
            assert!(repo().join(s).exists(), "{} の見本 {s} がない", m.id);
        }
    }
}

#[test]
fn 目的の語から探せる() {
    assert_eq!(search("クールダウン")[0].id, "cooldown");
    assert_eq!(search("お金")[0].id, "resource");
    assert_eq!(search("盤")[0].id, "grid");
    // 複数の語はどれも含むもの
    assert!(search("時間 毒").iter().all(|m| m.id == "agenda"));
    assert!(search("存在しない語").is_empty());
    assert_eq!(search("").len(), CATALOG.len());
}

#[test]
fn 足場を代表的な引数で生成すると見本の生成物と同じになる() {
    let dir = repo().join("examples/misc/patterns");
    if !dir.exists() {
        return;
    }
    for (id, name) in [
        ("state-machine", "door"),
        ("cooldown", "turret"),
        ("resource", "purse"),
    ] {
        for f in scaffold::generate(id, name, "misc-patterns", &[]).unwrap() {
            let committed = std::fs::read_to_string(dir.join(&f.path)).unwrap();
            assert_eq!(
                f.body, committed,
                "{} が生成し直した中身と違う(cargo run -p omochabox-cli -- pattern apply {id} --name {name} --dir examples/misc/patterns で作り直す)",
                f.path
            );
        }
    }
}

#[test]
fn 状態機械の引数を当てる() {
    let files = scaffold::generate(
        "state-machine",
        "light",
        "my-game",
        &[
            ("states".into(), "off,on".into()),
            ("transitions".into(), "toggle:off>on,toggle:on>off".into()),
        ],
    )
    .unwrap();
    assert_eq!(files[0].path, "src/light.rs");
    assert!(files[0]
        .body
        .contains("State::Off => moved(state, State::On),"));
    // 全部の状態から移れるコマンドには「効かない」の腕を作らない
    assert!(!files[0].body.contains("ignored(state, \"toggle\")"));
    assert!(files[1]
        .body
        .contains("use my_game::light::rules::{Command, Rules};"));
    assert!(files[2].body.contains("toggle"));
}

#[test]
fn 使えない名前と読めない引数は生成しない() {
    let gen = |id: &str, name: &str, p: &[(&str, &str)]| {
        let p: Vec<(String, String)> = p
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        scaffold::generate(id, name, "c", &p)
    };
    assert_eq!(gen("nope", "a", &[]), Err(Error::Unknown("nope".into())));
    assert_eq!(gen("grid", "a", &[]), Err(Error::NotPattern("grid".into())));
    for bad in ["Door", "use", "step", "1x", ""] {
        assert_eq!(gen("cooldown", bad, &[]), Err(Error::BadName(bad.into())));
    }
    assert_eq!(
        gen("cooldown", "a", &[("speed", "1")]),
        Err(Error::UnknownParam("speed".into()))
    );
    assert!(matches!(
        gen("cooldown", "a", &[("cooldown", "0")]),
        Err(Error::BadParam { .. })
    ));
    assert!(matches!(
        gen("resource", "a", &[("max", "3"), ("start", "4")]),
        Err(Error::BadParam { .. })
    ));
    assert!(matches!(
        gen("state-machine", "a", &[("transitions", "go:x>y")]),
        Err(Error::BadParam { .. })
    ));
    assert!(matches!(
        gen(
            "state-machine",
            "a",
            &[("transitions", "open:closed>open,open:closed>locked")]
        ),
        Err(Error::BadParam { .. })
    ));
}

const DOC: &str = "\
# 扉の仕様

扉は状態機械で、待ち時間のあいだは開かない。待ち時間は `cooldown` で数える。

```rust
// 待ち時間(コードの中は変えない)
```

[待ち時間](https://example.com) のリンクも変えない。もう一度出てくる待ち時間はそのまま。
";

#[test]
fn 文書の最初の用語にリンクを付け末尾に用語の節を付ける() {
    let g = Glossary::builtin();
    let out = g.annotate(DOC, false);
    assert!(out.contains("扉は[状態機械](#用語-状態機械)で、[待ち時間](#用語-待ち時間)のあいだは開かない。待ち時間は `cooldown`"), "{out}");
    assert!(out.contains("// 待ち時間(コードの中は変えない)"));
    assert!(out.contains("[待ち時間](https://example.com)"));
    assert!(out.contains("# 扉の仕様\n"), "見出しは変えない");
    assert!(out.contains("<a id=\"用語-待ち時間\"></a>**待ち時間**(`State::cooldown`)"));
    // もう一度付けても同じ
    assert_eq!(g.annotate(&out, false), out);
}

#[test]
fn 全部の出現にリンクを付けられる() {
    let out = Glossary::builtin().annotate("待ち時間と待ち時間\n", true);
    assert!(out.starts_with("[待ち時間](#用語-待ち時間)と[待ち時間](#用語-待ち時間)\n"));
}

#[test]
fn 文書の用語集の表を読んで足す() {
    let md = "\
## 2. 用語集

| 日本語 | 識別子 | 説明 |
|---|---|---|
| 階 | `Dungeon::floor` | 1〜10 |
| 罠(トラップ) | `Trap` | 踏むと発動する |
| 待ち時間 | `Unit::cooldown` | 攻撃後のティック数 |

| 別の表 | a | b |
|---|---|---|
| 無関係 | x | y |
";
    let mut g = Glossary::new();
    assert_eq!(g.add_markdown(md, "SPEC.md"), 3);
    g.add_builtin();
    let trap = g.get("罠").unwrap();
    assert_eq!(trap.aliases, vec!["トラップ".to_string()]);
    assert_eq!(trap.ident, "Trap");
    // 同じ名前は先に読んだ文書のほうが勝つ
    assert_eq!(g.get("待ち時間").unwrap().source, "SPEC.md");
    assert!(g.get("無関係").is_none());
    let out = g.annotate("トラップを踏んだ\n", false);
    assert!(out.starts_with("[トラップ](#用語-罠)を踏んだ"));
}

#[test]
fn json_は引用符と改行を逃がす() {
    assert_eq!(json::string("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    let m = json::mechanic(find("cooldown").unwrap());
    assert!(m.starts_with("{\"id\":\"cooldown\""));
    assert!(m.contains("\"template\":true"));
}

fn machine(states: &str, transitions: &str) -> Result<Vec<scaffold::File>, Error> {
    let param = |k: &str, v: &str| (k.to_string(), v.to_string());
    scaffold::generate(
        "state-machine",
        "door",
        "my_rules",
        &[param("states", states), param("transitions", transitions)],
    )
}

#[test]
fn 生成するとコンパイルできない名前は断る() {
    for (states, transitions) in [
        // 同じ状態が2つ
        ("closed,open,closed", "push:closed>open"),
        // 列挙子の名前が重なる(どちらも `A1`)
        ("a1,a_1", "push:a1>a_1"),
        // コマンドの列挙子の名前が重なる
        ("closed,open", "push1:closed>open,push_1:open>closed"),
        // 雛形の中の関数と重なる
        ("closed,open", "moved:closed>open"),
        ("closed,open", "ignored:closed>open"),
        // 列挙子が予約語 `Self` になる
        ("self_,open", "push:self_>open"),
    ] {
        assert!(
            matches!(machine(states, transitions), Err(Error::BadParam { .. })),
            "{states} / {transitions}"
        );
    }
    assert!(machine("closed,open", "push:closed>open").is_ok());
}

#[test]
fn 名前が空の用語の行は読み飛ばす() {
    let mut g = Glossary::new();
    g.add_markdown(
        "| 用語 | 識別子 | 説明 |\n|---|---|---|\n| （） | `X` | 名前がない |\n| 盾 | `Shield` | 防ぐ |\n",
        "SPEC.md",
    );
    let names: Vec<&str> = g.entries().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["盾"]);
}

#[test]
fn 波線で囲んだコードの中と_別の記号の行をまたぐ囲みは変えない() {
    let mut g = Glossary::new();
    g.add_markdown(
        "| 用語 | 識別子 | 説明 |\n|---|---|---|\n| 盾 | `Shield` | 防ぐ |\n",
        "SPEC.md",
    );
    let text = "~~~text\n盾\n```\n盾\n~~~\n````md\n```\n盾\n````\n盾を構える\n";
    let out = g.annotate(text, false);
    assert!(
        out.starts_with(
            "~~~text\n盾\n```\n盾\n~~~\n````md\n```\n盾\n````\n[盾](#用語-盾)を構える\n"
        ),
        "{out}"
    );
}

#[test]
fn 先頭に_bom_のある文書も見出しと用語集を読め_bom_は残す() {
    let mut g = Glossary::new();
    let table = "\u{feff}| 用語 | 識別子 | 説明 |\n|---|---|---|\n| 罠 | `Trap` | 踏むと動く |\n";
    assert_eq!(g.add_markdown(table, "SPEC.md"), 1);
    let out = g.annotate("\u{feff}# 罠\n\n罠を踏む\n", false);
    assert!(out.starts_with("\u{feff}# 罠\n\n[罠]("), "{out}");
    assert_eq!(g.annotate(&out, false), out);
}
