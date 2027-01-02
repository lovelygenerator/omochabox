//! 「新しく作る」の検査: ひな形のログ・Rust の爆弾との一致・ページに渡すもの・言葉。
//! 方言 rule そのもの(誤りの位置と文など)は omochabox-yomi/tests/rule.rs。

use omochabox::Lang;
use playground_rules::{run_new, run_script};

const EMPTY: &str = include_str!("../../new/empty.rule.yomi");
const BOMB: &str = include_str!("../../new/bomb.rule.yomi");
const DICE: &str = include_str!("../../new/dice.rule.yomi");
const LINE3: &str = include_str!("../../new/line3.rule.yomi");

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
        (EMPTY, include_str!("../../new/empty.scn"), "■ 終了: clear"),
        (BOMB, include_str!("../../new/bomb.scn"), "■ 終了: boom"),
        (DICE, include_str!("../../new/dice.scn"), "■ 終了: win"),
        (LINE3, include_str!("../../new/line3.scn"), "■ 終了: draw"),
    ] {
        let log = log(rules, source).unwrap();
        assert!(log.contains(last), "{log}");
    }
}

#[test]
fn 爆弾のログは見本の爆弾と同じになる() {
    let source = "light 3\nlight 2\nstep 2\nlight 5\nstep 1\nlight 1\n";
    let bomb = include_str!("../../../omochabox-yomi/tests/bomb/bomb.yomi");
    let sample = Lang::Ja.scope(|| run_script("bomb", "", bomb, source).unwrap().log);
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
    assert!(r.info.contains(r#""roles":null"#));
    let line3 = run_new("", LINE3, "");
    assert!(line3.info.contains(r#""roles":["p1","p2"]"#));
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
    let waiting = state(LINE3, "put p1 5");
    assert_eq!(waiting, ". . .\n. O .\n. . .\n□ 入力待ち: p2");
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
        (
            include_str!("../../new/line3.en.rule.yomi"),
            include_str!("../../new/line3.en.scn"),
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
