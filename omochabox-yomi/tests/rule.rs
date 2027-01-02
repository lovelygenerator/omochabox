//! 方言 rule(`*.rule.yomi`)の検査: 宣言の読み方・誤りの位置と文・ログ・Fuzz・コマンド。

use std::process::{Command as Process, Output};
use std::rc::Rc;

use omochabox::{Lang, RuleSet};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::testing::{parallel, Driver, Fuzz};
use omochabox_runtime::Format;
use omochabox_yomi::rule::{self, sound, AnyCommand, Event, Game, Rules, State, Text};
use omochabox_yomi::yomi_core::Value;

const BOMB: &str = include_str!("../../playground/new/bomb.rule.yomi");
const LINE3: &str = include_str!("../../playground/new/line3.rule.yomi");
const DICE: &str = include_str!("../../playground/new/dice.rule.yomi");

omochabox_yomi::rule_file!(Bomb, "../../playground/new/bomb.rule.yomi");
omochabox_yomi::rule_file!(Line3, "../../playground/new/line3.rule.yomi");
omochabox_yomi::rule_file!(Dice, "../../playground/new/dice.rule.yomi");

/// 2人が数を1つずつ出し、そろったら次のステップで比べる(同時の入力)。役割を書かない wait も使う。
const PICK: &str = r#"role P1, P2

state {
    started: bool = false
    p1: Option<int> = None
    p2: Option<int> = None
    result: str = ""
}

event {
    Picked(who: Role) "${who} が出した"
    Opened(a: int, b: int) "${a} と ${b}"
}

command start() {
    s.started = true
}

command pick(who: Role, n: int) {
    match who {
        Role::P1 => { s.p1 = Some(n) }
        Role::P2 => { s.p2 = Some(n) }
    }
    emit Picked(who)
}

step open {
    let a = s.p1.unwrap_or(0)
    let b = s.p2.unwrap_or(0)
    s.result = if a > b { "${Role::P1}_win" } else if a < b { "${Role::P2}_win" } else { "draw" }
    emit Opened(a, b)
}

finish s.result if s.result != ""
wait if !s.started
wait Role::P2 if s.p2.is_none()
wait Role::P1 if s.p1.is_none()
"#;

/// 日本語のログ。誤りは、その文。
fn log(rules: &str, source: &str) -> Result<String, String> {
    Lang::Ja.scope(|| {
        let game = Rc::new(Game::compile("ルール", rules)?);
        rule::run(&game, source, None)
            .log
            .map_err(|e| e.to_string())
    })
}

/// ルールの一部を書き換える(元の文がちょうど1回出ることも確かめる)。
fn edit(rules: &str, from: &str, to: &str) -> String {
    assert_eq!(rules.matches(from).count(), 1, "{from}");
    rules.replace(from, to)
}

#[test]
fn 宣言は_state_だけでもよく_値は複数の行に書ける() {
    let rules = "state {\n    a: list<int> = [\n        1,\n        2,\n    ]\n    b: str = \"{\" // }\n}\nshow {\n    for x in s.a {\n        line \"${s.b}${x}\"\n    }\n}\n";
    let log = log(rules, "show").unwrap();
    assert!(log.contains("→ {1") && log.contains("→ {2"), "{log}");
}

#[test]
fn 台本の誤りは行と理由が返る() {
    for (source, reason) in [
        ("play", "play の引数は1個"),
        ("play jump", "roll・hold のどれかを書いてください"),
        ("start x", "整数を書いてください"),
        ("fly", "fly"),
        (
            "#!as p1",
            "1行目: 見る人(#!as)を読めません: このルールには役割の宣言がありません",
        ),
        ("#!from late", "開始局面"),
        ("step until finished max 3", "3"),
    ] {
        let e = log(DICE, source).unwrap_err();
        assert!(e.contains(reason), "{source}: {e}");
    }
}

#[test]
fn ルールの誤りは書いた行と桁に出る() {
    for (from, to, place, reason) in [
        // 中身の誤り
        (
            "s.fuse = Some(fuse)",
            "s.fuse = Some(fuse2)",
            "18:19",
            "'fuse2'",
        ),
        ("emit Lit(fuse)", "emit Litt(fuse)", "19:15", "'Litt'"),
        ("emit Lit(fuse)", "emit Lit(true)", "19:14", "期待: int"),
        ("fuse > 0 else", "fuze > 0 else", "17:46", "'fuze'"),
        ("火はついていない\"", "${s.x}\"", "38:74", "'x'"),
        (
            "あと${left})\"\n    Burn",
            "${lef})\"\n    Burn",
            "9:33",
            "'lef'",
        ),
        ("if s.exploded\n", "if s.explode\n", "35:20", "'explode'"),
        ("light(fuse: int)", "light(fuse: in)", "15:21", "'in'"),
        ("= false", "= 3", "5:22", "期待: bool"),
        // 宣言の形の誤り
        (
            "emit Lit(fuse)",
            "if true { emit Lit(fuse) }",
            "19:15",
            "行の先頭",
        ),
        (" else Ignored\n", "\n", "17:5", "require 条件 else"),
        (
            "finish \"boom\" if s.exploded",
            "finish \"boom\"",
            "35:1",
            "finish",
        ),
        ("light(fuse: int)", "light(fuse)", "15:15", "名前: 型"),
        ("light(fuse: int)", "light", "15:1", "command 名前"),
        (
            "light(fuse: int)",
            "step(fuse: int)",
            "15:9",
            "組み込みの語",
        ),
        ("light(fuse: int)", "light(s: int)", "15:15", "状態の名前"),
        ("step burn", "step light", "22:6", "もうあります"),
        (
            "exploded: bool = false",
            "exploded: bool",
            "5:5",
            "始めの値",
        ),
        ("state {", "stat {", "3:1", "ここに書けるのは"),
        ("event {", "event", "8:1", "event {"),
        ("event {", "state {", "8:1", "1つだけ"),
        ("\"ドカン!\"", "\"ドカン!", "11:24", "閉じていません"),
        (
            "\"何も起きない\"\n}",
            "\"何も起きない\"\n",
            "8:1",
            "閉じていません",
        ),
        ("finish", "}\nfinish", "35:1", "対になる"),
    ] {
        let e = log(&edit(BOMB, from, to), "").unwrap_err();
        assert!(e.starts_with(&format!("ルール:{place}: ")), "{to}: {e}");
        assert!(e.contains(reason) && e.lines().count() == 1, "{to}: {e}");
    }
    assert!(log("", "").unwrap_err().contains("state {"));
    let list = edit(DICE, "seed: int", "seed: Option<int>");
    let list = edit(&list, "rand::Rng::new(seed)", "rand::Rng::new(1)");
    assert!(log(&list, "").unwrap_err().contains("台本に書けません"));
}

#[test]
fn 役割と入力待ちの誤りも書いた行と桁に出る() {
    for (from, to, place, reason) in [
        ("role P1, P2", "role", "2:1", "role P1, P2"),
        ("role P1, P2", "role P1 P2", "2:9", "role P1, P2"),
        ("role P1, P2", "role P1, p2", "2:10", "大文字で始まる"),
        ("role P1, P2", "role P1, P2,", "2:12", "role P1, P2"),
        ("role P1, P2", "role P1, P2, P1", "2:14", "もうあります"),
        ("role P1, P2", "role P1, P2\nrole P3", "3:1", "1つだけ"),
        ("wait s.turn", "wait", "39:1", "wait 役割 if 条件"),
        ("wait s.turn", "wait s.turn if", "39:1", "wait 役割 if 条件"),
        ("wait s.turn", "wait s.trn", "39:8", "'trn'"),
        ("wait s.turn", "wait 3", "39:6", "int"),
        ("wait s.turn", "wait s.turn if 3", "39:16", "bool"),
    ] {
        let e = log(&edit(LINE3, from, to), "").unwrap_err();
        assert!(e.starts_with(&format!("ルール:{place}: ")), "{to}: {e}");
        assert!(e.contains(reason) && e.lines().count() == 1, "{to}: {e}");
    }
    let e = log("state {\n    a: int = 1\n}\nwait s.a\n", "").unwrap_err();
    assert!(
        e.starts_with("ルール:4:6: ") && e.contains("役割を role"),
        "{e}"
    );
}

#[test]
fn 何行にも分けて書いた_const_を読み_閉じ忘れは始まりの行に出る() {
    let e = log(&edit(LINE3, "    [1, 5, 9], [3, 5, 7],\n]\n", ""), "").unwrap_err();
    assert!(e.starts_with("ルール:5:1: ") && e.contains("( か ["), "{e}");
}

#[test]
fn 入力を待つ間はステップが動かず_待つ役割は宣言した順になる() {
    let game = Rc::new(Game::compile("r", PICK).unwrap());
    assert_eq!(game.warnings(), [""; 0]);
    let play = |source: &str| Lang::Ja.scope(|| rule::run(&game, source, None));
    // 名前のある wait が1つでも成り立てば、その役割を待つ
    assert_eq!(play("").state, "□ 入力待ち: p1・p2");
    assert_eq!(
        play("pick p1 1\npick p2 1").state,
        "□ 入力待ち",
        "役割を書かない wait"
    );
    assert_eq!(play("start\npick p1 3").state, "□ 入力待ち: p2");
    assert_eq!(play("start\npick p1 3\npick p2 5").state, "");

    let run = play("start\npick p2 5\nstep 3\npick p1 3\nstep until awaiting max 3\n");
    let log = run.log.unwrap();
    assert_eq!(log.matches("3 と 5").count(), 1, "{log}");
    assert!(log.contains("■ 終了: p2_win"), "{log}");
    assert_eq!(run.state, "■ 終了: p2_win");
}

#[test]
fn 待つ役割は_option_と_list_でも書ける() {
    for (wait, state) in [
        ("Some(Role::P2)", "□ 入力待ち: p2"),
        ("[Role::P2, Role::P1, Role::P2]", "□ 入力待ち: p1・p2"),
        ("s.board[0]", ""),
        ("[Role::P1].iter().find(|r| r != s.turn)", ""),
    ] {
        let rules = edit(LINE3, "wait s.turn", &format!("wait {wait}"));
        let game = Rc::new(Game::compile("r", &rules).unwrap());
        let got = Lang::Ja.scope(|| rule::run(&game, "", None)).state;
        // 始めの3行は盤
        let waiting = got.lines().skip(3).collect::<String>();
        assert_eq!(waiting, state, "{wait}");
    }
}

#[test]
fn 三目並べは台本どおり引き分けになり_役割を選んでも同じログになる() {
    let source = include_str!("../../playground/new/line3.scn");
    let whole = log(LINE3, source).unwrap();
    assert!(whole.contains("p1 の番ではない") && whole.contains("■ 終了: draw"));
    // 役割ごとに隠す書き方は、まだない(始めの行のコメントと差し替えて、行番号をそろえる)
    let (_, rest) = source.split_once('\n').unwrap();
    assert_eq!(log(LINE3, &format!("#!as p1\n{rest}")), Ok(whole));
    let e = log(LINE3, "#!as p3\n").unwrap_err();
    assert!(e.contains("役割「p3」はありません(p1・p2 のどれか"), "{e}");

    let entry = Entry::with_roles::<Text<Line3>>("line3");
    assert!(entry.render_as(source, Format::Text, "p2").unwrap().is_ok());
    assert!(entry.describe_json().contains(r#""roles":["p1","p2"]"#));
}

#[test]
fn 三目並べの_fuzz_は_待っている役割と決着を確かめる() {
    let runs = rule::fuzz::<Line3>(0..=10, |before, after, events| {
        let put = events.iter().any(|e| e.name() == Some("Put"));
        let (from, to) = (Rules::status(before), Rules::status(after));
        if put && from.awaiting_roles() == to.awaiting_roles() {
            return Err("置いたのに手番が変わらない".into());
        }
        if from.is_finished() && before != after {
            return Err("決着した後に盤が変わった".into());
        }
        Ok(())
    })
    .seeds(1..=60)
    .run();
    for result in ["p1_win", "p2_win"] {
        assert!(runs.iter().any(|r| r.result() == Some(result)), "{result}");
    }
}

#[test]
fn 実行時の誤りは理由と行が返る() {
    for (from, to, what, reason) in [
        (
            "emit Lit(fuse)",
            "emit Lit(fuse / 0)",
            "command light",
            "19 行目",
        ),
        ("emit Lit(fuse)", "while true {}", "command light", "上限"),
        (
            "s.exploded = true",
            "s.exploded = 1 / 0 == 1",
            "step burn",
            "29 行目",
        ),
        ("if s.exploded\n", "if 1 / 0 == 1\n", "finish", "35 行目"),
    ] {
        let e = log(&edit(BOMB, from, to), "light 1\nstep 3\n").unwrap_err();
        assert!(
            e.contains(&format!("ルールの {what} で止まりました")),
            "{e}"
        );
        assert!(e.contains(reason), "{e}");
    }
}

#[test]
fn bom_と_crlf_のファイルも読める() {
    let windows = format!("\u{feff}{}", BOMB.replace('\n', "\r\n"));
    let source = include_str!("../../playground/new/bomb.scn");
    assert_eq!(log(&windows, source), log(BOMB, source));
    assert!(rule::lower(&windows).is_some());
}

#[test]
fn 誤りの文の言葉を選べる() {
    let japanese = |s: &str| s.chars().any(|c| ('ぁ'..='龠').contains(&c));
    for (from, to, expected) in [
        (
            "step burn",
            "step",
            "r.yomi:22:1: error: write it as `step name {`",
        ),
        ("emit Lit(fuse)", "emit Litt(fuse)", "r.yomi:19:15: error: "),
    ] {
        let e = Lang::En
            .scope(|| Game::compile("r.yomi", &edit(BOMB, from, to)))
            .unwrap_err();
        assert!(e.starts_with(expected) && !japanese(&e), "{to}: {e}");
    }
}

#[test]
fn 始めから実行時エラーになるルールは_読み込みで断る() {
    let e = log(&edit(DICE, "turns: int = 0", "turns: int = 1 / 0"), "").unwrap_err();
    assert!(e.contains("0"), "{e}");
}

#[test]
fn 警告は書いた行に出て_変換が足した部分の警告は出ない() {
    for rules in [BOMB, DICE, LINE3] {
        assert_eq!(Game::compile("r", rules).unwrap().warnings(), [""; 0]);
    }
    let unused = edit(
        BOMB,
        "    s.fuse = Some(fuse)\n",
        "    let spare = 1\n    s.fuse = Some(fuse)\n",
    );
    let game = Game::compile("r", &unused).unwrap();
    let all = game.warnings();
    assert!(
        all.len() == 1 && all[0].starts_with("r:18:9: warning: ") && all[0].contains("spare"),
        "{all:?}"
    );
}

#[test]
fn ほかのルール集合と同じに_登録表と進め役で使える() {
    let entry = Entry::new::<Text<Bomb>>("bomb");
    let log = Lang::En.scope(|| entry.render("light 1\nstep\nshow\n", Format::Text).unwrap());
    assert!(
        log.contains("ドカン!") && log.contains("■ finished: boom"),
        "{log}"
    );

    let mut driver = Driver::<Rules<Bomb>>::new(State::default());
    driver.line("light 2");
    driver.steps(2);
    assert_eq!(
        driver.events().last().and_then(Event::name),
        Some("Exploded")
    );
}

fn exploded(s: &State<Bomb>) -> bool {
    matches!(s.field("exploded"), Some(Value::Bool(true)))
}

#[test]
fn fuzz_は宣言されたコマンドを全部使い_不変条件を確かめる() {
    let runs = rule::fuzz::<Bomb>(-1..=5, |before, after, events| {
        if exploded(before) && before != after {
            return Err("爆発した後に状態が変わった".into());
        }
        let boom = events.iter().any(|e| e.name() == Some("Exploded"));
        if boom != (!exploded(before) && exploded(after)) {
            return Err("Exploded と「爆発した」が一致しない".into());
        }
        Ok(())
    })
    .seeds(1..=30)
    .run();
    assert!(runs
        .iter()
        .all(|r| r.steps > 0 && r.result() == Some("boom")));

    let runs = rule::fuzz::<Dice>(0..=99, |_, _, _| Ok(()))
        .seeds(1..=30)
        .run();
    for line in ["start ", "play roll", "play hold"] {
        let used = runs.iter().any(|r| r.scenario().contains(line));
        assert!(used, "{line}");
    }
    // 操作列は、そのまま台本になる
    let source = runs[0].scenario();
    assert!(
        Entry::new::<Text<Dice>>("dice").run(&source).is_ok(),
        "{source}"
    );
}

#[test]
fn 並列に流しても結果は同じ() {
    let play = |threads| {
        let runs = parallel(1..=24, threads, |seeds| {
            rule::fuzz::<Dice>(0..=99, |_, _, _| Ok(()))
                .seeds(seeds)
                .run()
        });
        runs.iter()
            .map(|r| format!("{:?} {:?}", r.state, r.events))
            .collect::<Vec<_>>()
    };
    assert_eq!(play(1), play(4));
}

#[test]
fn 組み込みの_fuzz_でも毎ステップのルールが動き_不変条件の崩れは再現手順になる() {
    let failed = std::panic::catch_unwind(|| {
        Lang::En.scope(|| {
            Fuzz::<Rules<Bomb>>::new()
                .policy(AnyCommand::new(-1..=5))
                .command_chance(1, 2)
                .check(|_, after, events| {
                    sound(after, events)?;
                    if exploded(after) {
                        return Err("爆発した".into());
                    }
                    Ok(())
                })
                .run()
        })
    })
    .err()
    .expect("爆発するので崩れる");
    let text = failed.downcast_ref::<String>().unwrap();
    assert!(text.contains("  light 2\n  step 2\n"), "{text}");
}

#[test]
fn コマンドは1行の書式で往復する() {
    for line in ["play roll", "start -3"] {
        let command = Rules::<Dice>::parse_line(line).unwrap();
        assert_eq!(Rules::<Dice>::format_command(&command), line);
    }
}

// ---- コマンド omochabox-yomi

fn cli(args: &[&str]) -> Output {
    Process::new(env!("CARGO_BIN_EXE_omochabox-yomi"))
        .args(args)
        .env("OMOCHABOX_LANG", "en")
        .output()
        .unwrap()
}

/// 終了コード・標準出力・標準エラー。
fn parts(out: &Output) -> (Option<i32>, String, String) {
    let text = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

const BOMB_PATH: &str = "../playground/new/bomb.rule.yomi";
const BOMB_SCN: &str = "../playground/new/bomb.scn";

/// `rules` を一時ファイルに書いて `f` に渡す。
fn with_file<T>(name: &str, rules: &str, f: impl FnOnce(&str) -> T) -> T {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, rules).unwrap();
    f(path.to_str().unwrap())
}

#[test]
fn コマンドで台本を流し_一覧と変換後の_yomi_を出せる() {
    let (code, out, err) = parts(&cli(&[BOMB_PATH, BOMB_SCN]));
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert!(out.contains("■ finished: boom"), "{out}");

    let (_, out, _) = parts(&cli(&[BOMB_PATH]));
    assert_eq!(
        out,
        "commands:\n  light <fuse: int>\nrules applied every step:\n  1. burn\n"
    );
    let (_, out, _) = parts(&cli(&[BOMB_PATH, "--commands", "--format", "jsonl"]));
    assert!(out.starts_with(r#"{"name":"bomb","#), "{out}");
    let (_, out, _) = parts(&cli(&["../playground/new/line3.rule.yomi"]));
    assert!(out.contains("put <who: p1 | p2> <cell: int>"), "{out}");
    assert!(out.ends_with("roles (#!as): p1, p2\n"), "{out}");
    let (_, out, _) = parts(&cli(&[BOMB_PATH, "--core"]));
    assert!(out.contains("pub struct State {"), "{out}");
    let (_, out, _) = parts(&cli(&[BOMB_PATH, BOMB_SCN, "--expand"]));
    assert!(out.contains("light 3"), "{out}");
}

#[test]
fn コマンドの_fuzz_は実行時エラーを再現手順つきで見つける() {
    let (code, out, _) = parts(&cli(&[BOMB_PATH, "--fuzz", "--seeds", "20"]));
    assert!(code == Some(0) && out.contains("  boom: 20\n"), "{out}");

    let broken = [
        // ルールの中・文言・表示
        (
            "s.fuse = Some(left - 1)",
            "s.fuse = Some(left / 0)",
            "step burn",
            "step 1",
        ),
        (
            "じりじり…あと${left}",
            "${1 / (left - left)}",
            "the wording of event",
            "step 1",
        ),
        (
            "火がついている(あと${left})",
            "${1 / (left - left)}",
            "show",
            "light ",
        ),
    ];
    for (i, (from, to, what, ops)) in broken.into_iter().enumerate() {
        let name = format!("broken{i}.rule.yomi");
        let (code, out, err) = with_file(&name, &edit(BOMB, from, to), |path| {
            parts(&cli(&[path, "--fuzz"]))
        });
        assert_eq!((code, out.as_str()), (Some(1), ""), "{err}");
        assert!(
            err.contains(&format!("the rules stopped in {what} ")),
            "{err}"
        );
        assert!(
            err.contains("shrunk reproduction") && err.contains(ops),
            "{err}"
        );
        assert!(!err.contains("panicked"), "{err}");
    }
}

#[test]
fn コマンドは誤りをファイルの位置つきで出し_効かない指定を断る() {
    let (code, _, err) = with_file(
        "typo.rule.yomi",
        &edit(BOMB, "emit Lit(", "emit Litt("),
        |p| {
            let (code, out, err) = parts(&cli(&[p, BOMB_SCN]));
            assert!(err.starts_with(&format!("{p}:19:15: error: ")), "{err}");
            (code, out, err)
        },
    );
    assert_eq!(code, Some(1), "{err}");
    let (code, _, err) = with_file("bad.scn", "fly\n", |p| parts(&cli(&[BOMB_PATH, p])));
    assert!(
        code == Some(1) && err.contains("bad.scn: ") && err.contains("fly"),
        "{err}"
    );
    for args in [
        &[][..],
        &[BOMB_PATH, "--seeds", "3"],
        &[BOMB_PATH, "--fuzz", "--ints", "5..1"],
        &[BOMB_PATH, "--expand"],
        &[BOMB_PATH, BOMB_SCN, "--fuzz"],
        &[BOMB_PATH, "--core", "--format", "jsonl"],
    ] {
        let (code, _, err) = parts(&cli(args));
        assert!(
            code == Some(2) && err.starts_with("usage: "),
            "{args:?}: {err}"
        );
    }
}
