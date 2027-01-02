//! 「新しく作る」(方言 rule)の検査: ひな形のログ・Rust の爆弾との一致・誤りの位置と文。

use playground_rules::{run_new, run_script};

const EMPTY: &str = include_str!("../../new/empty.rule.yomi");
const BOMB: &str = include_str!("../../new/bomb.rule.yomi");
const DICE: &str = include_str!("../../new/dice.rule.yomi");

fn log(rules: &str, source: &str) -> Result<String, String> {
    run_new("", rules, source).log
}

/// ルールの一部を書き換える(元の文がちょうど1回出ることも確かめる)。
fn edit(rules: &str, from: &str, to: &str) -> String {
    assert_eq!(rules.matches(from).count(), 1, "{from}");
    rules.replace(from, to)
}

#[test]
fn ひな形は付いている台本で決着する() {
    for (rules, source, last) in [
        (
            EMPTY,
            include_str!("../../new/empty.scn"),
            "■ finished: clear",
        ),
        (BOMB, include_str!("../../new/bomb.scn"), "■ finished: boom"),
        (DICE, include_str!("../../new/dice.scn"), "■ finished: win"),
    ] {
        let log = log(rules, source).unwrap();
        assert!(log.contains(last), "{log}");
    }
}

#[test]
fn 爆弾のログは見本の爆弾と同じになる() {
    let source = "light 3\nlight 2\nstep 2\nlight 5\nstep 1\nlight 1\n";
    let bomb = include_str!("../../../omochabox-yomi/tests/bomb/bomb.yomi");
    let sample = run_script("bomb", "", bomb, source).unwrap().log;
    // 見本には決着の宣言がなく、ステップの呼び名が違う
    let new = log(BOMB, source).unwrap().replace("[ステップ", "[t");
    let new: Vec<_> = new.lines().filter(|l| !l.contains('■')).collect();
    assert_eq!(new, sample.lines().collect::<Vec<_>>());
}

#[test]
fn 説明にはコマンドと引数が入り_変換後の_yomi_も返る() {
    let r = run_new("", DICE, "");
    assert!(r.info.contains(
        r#"{"name":"play","params":[{"name":"how","type":"roll | hold","options":["roll","hold"]}],"staging":false}"#
    ));
    assert!(r
        .core
        .contains("pub fn play(s: &mut State, __ev: &mut list<Event>, how: Move) {"));
    // 型の誤りがあっても、変換後の yomi は見られる
    let wrong = run_new("", &edit(DICE, "hand: int = 0", "hand: int = true"), "");
    assert!(wrong.log.is_err() && wrong.core.contains("hand: true,"));
}

#[test]
fn 今の状態は台本を流し終えたもので_止まったときは止まる前のものになる() {
    let state = |rules: &str, source: &str| run_new("", rules, source).state;
    assert_eq!(state(BOMB, ""), "火はついていない");
    assert_eq!(state(BOMB, "light 3\nstep"), "火がついている(あと2)");
    assert_eq!(
        state(BOMB, "light 1\nstep"),
        "火はついていない\n■ 終了: boom"
    );
    let stops = edit(BOMB, "s.fuse = Some(left - 1)", "s.fuse = Some(left / 0)");
    assert_eq!(state(&stops, "light 3\nstep"), "火がついている(あと3)");
    assert_eq!(state("", ""), "");
}

#[test]
fn 出来事の文言は省け_jsonl_には値が出る() {
    let rules = edit(
        BOMB,
        "Lit(left: int)     \"火がついた(あと${left})\"",
        "Lit(left: int)",
    );
    assert!(log(&rules, "light 3").unwrap().contains("・Lit(3)\n"));
    let json = run_new("jsonl", BOMB, "light 3").log.unwrap();
    assert!(
        json.contains(r#""text":"火がついた(あと3)","value":"Event::Lit(3)""#),
        "{json}"
    );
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
        ("play", "`play` takes 1 argument(s), but 0 given"),
        ("play jump", "roll・hold のどれかを書いてください"),
        ("start x", "整数を書いてください"),
        ("fly", "unknown command `fly`"),
        ("#!as p1", "役割"),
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

/// 英語のページでは、誤りの文とひな形が英語になる(見本の文言は変わらない)。
#[test]
fn 英語のページでは誤りもひな形も英語になる() {
    playground_rules::set_english(1);
    let japanese = |s: &str| s.chars().any(|c| ('ぁ'..='龠').contains(&c) && c != '・');
    for (rules, source) in [
        (
            include_str!("../../new/empty.en.rule.yomi"),
            include_str!("../../new/empty.en.scn"),
        ),
        (
            include_str!("../../new/bomb.en.rule.yomi"),
            include_str!("../../new/bomb.en.scn"),
        ),
        (
            include_str!("../../new/dice.en.rule.yomi"),
            include_str!("../../new/dice.en.scn"),
        ),
    ] {
        let log = log(rules, source).unwrap();
        assert!(log.contains("■ finished: ") && !japanese(&log), "{log}");
    }
    for (from, to, expected) in [
        (
            "emit Lit(fuse)",
            "if true { emit Lit(fuse) }",
            "Rules:19:15: error: write emit at the start of a line",
        ),
        (
            "step burn",
            "step",
            "Rules:22:1: error: write it as `step name {`",
        ),
        ("emit Lit(fuse)", "emit Litt(fuse)", "Rules:19:15: error: "),
        (
            "emit Lit(fuse)",
            "emit Lit(fuse / 0)",
            "the rules stopped in command light (after 0 steps): ",
        ),
    ] {
        let e = log(&edit(BOMB, from, to), "light 1").unwrap_err();
        assert!(e.starts_with(expected) && !japanese(&e), "{to}: {e}");
    }
    let e = log(DICE, "play jump").unwrap_err();
    assert!(e.contains("write one of roll, hold"), "{e}");
}
