//! 書き換えていないルールのログが見本の期待ログと同じで、書き換えるとログか誤りの文に表れることを確かめる。

use playground_rules::run_script;

const FROG: &str = include_str!("../../../omochabox-yomi/tests/frog/frog.yomi");
const BOMB: &str = include_str!("../../../omochabox-yomi/tests/bomb/bomb.yomi");
const FROG_SCENARIOS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/tutorial/01-frog/scenarios"
);

/// ルールの一部を書き換える(元の文がちょうど1回出ることも確かめる)。
fn edit(rules: &str, from: &str, to: &str) -> String {
    assert_eq!(rules.matches(from).count(), 1, "{from}");
    rules.replace(from, to)
}

fn frog(rules: &str, source: &str) -> Result<String, String> {
    run_script("frog", "", rules, source).map(|r| r.log)
}

#[test]
fn 元のルールのログは見本の期待ログと一致し_知らせはない() {
    let mut count = 0;
    for path in std::fs::read_dir(FROG_SCENARIOS).unwrap() {
        let path = path.unwrap().path();
        if path.extension().is_none_or(|e| e != "scn") {
            continue;
        }
        let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap();
        let report = run_script("frog", "", FROG, &read(&path)).unwrap();
        let expected = read(&path.with_extension("expected.txt"));
        assert_eq!(report.log.trim_end(), expected.trim_end(), "{path:?}");
        assert_eq!(report.note, "");
        count += 1;
    }
    assert_eq!(count, 9);
}

#[test]
fn 爆弾は見本の台本で爆発し_書き換えると変わる() {
    let run = |rules: &str| run_script("bomb", "", rules, "light 3\nstep 3\nshow\n").map(|r| r.log);
    let log = run(BOMB).unwrap();
    assert!(log.contains("ドカン!"), "{log}");
    assert!(log.contains("Bomb { fuse: None, exploded: true }"), "{log}");
    let slow = run(&edit(
        BOMB,
        "[game::Event::Lit(fuse)]",
        "[game::Event::Lit(fuse + 7)]",
    ));
    assert!(slow.unwrap().contains("火がついた(あと10)"));
}

#[test]
fn かえるの残機や周期を変えるとログが変わる() {
    let log = frog(
        &edit(FROG, "const LIVES: int = 3", "const LIVES: int = 7"),
        "start 1\nshow\n",
    );
    assert!(log.unwrap().contains("残機7"));
}

#[test]
fn 状態のフィールドは足せる() {
    let rules = edit(
        FROG,
        "    rng: rand::Rng,\n}",
        "    rng: rand::Rng,\n    jumps: int,\n}",
    );
    let rules = edit(
        &rules,
        "rng: rand::Rng::new(0),\n",
        "rng: rand::Rng::new(0),\n        jumps: 0,\n",
    );
    assert_eq!(
        frog(&rules, "start 1\nhop up\nstep 5\nshow\n"),
        frog(FROG, "start 1\nhop up\nstep 5\nshow\n")
    );
}

#[test]
fn 書き方の誤りは行と列つきで返す() {
    let line = 1 + FROG
        .lines()
        .position(|l| l.contains("const LIVES"))
        .unwrap();
    let rules = edit(FROG, "const LIVES: int = 3", "const LIVES: int = three");
    let e = frog(&rules, "start 1\n").unwrap_err();
    assert!(e.starts_with(&format!("ルール:{line}:")), "{e}");
}

#[test]
fn 実行時の誤りは_fn_の名前と理由を返す() {
    let cases = [
        // 範囲の外
        ("n.tick += 1", "n.tick += n.offsets[99]", "fn count"),
        // 0 で割る
        (
            "n.time_left -= 1",
            "n.time_left -= 1 / (n.tick - n.tick)",
            "fn clock",
        ),
        // 終わらない
        (
            "n.time_left -= 1",
            "while true { n.time_left -= 0 }",
            "fn clock",
        ),
        // 見本の型に入らない
        (
            "const LIVES: int = 3",
            "const LIVES: int = 300",
            "lives が 300",
        ),
        // 画面が添字に使う値
        (
            "    n.frog = to\n",
            "    n.frog = to\n    n.frog.x = 40\n",
            "かえるの x が 40",
        ),
        // 無い fn
        ("fn clock(s", "fn clock2(s", "fn clock"),
    ];
    for (from, to, expected) in cases {
        let result = frog(&edit(FROG, from, to), "start 1\nhop up\nstep 20\n");
        let e = result.unwrap_err();
        assert!(e.contains(expected), "{e}");
    }
}

#[test]
fn 状態のフィールドの名前を変えると理由を返す() {
    let renamed = FROG.replace("last_cause", "cause_of_death");
    let e = frog(&renamed, "start 1\n").unwrap_err();
    assert!(e.contains("struct Crossing"), "{e}");
}

#[test]
fn 台本の誤りと_ないゲームも理由を返す() {
    assert!(frog(FROG, "start 1\njump\n").unwrap_err().contains('2'));
    assert!(frog(FROG, "#!as p1\nstart 1\n").is_err());
    assert!(run_script("duel", "", FROG, "start 1\n").is_err());
}

#[test]
fn 盤の絵に使う定数を変えると知らせる() {
    let note = |rules: &str| run_script("frog", "", rules, "start 1\n").unwrap().note;
    let pattern = edit(FROG, "\"..##.....##..\"", "\"..#......##..\"");
    assert!(note(&pattern).contains("pattern"));
    // 向きと周期は絵に出るので知らせない
    assert_eq!(
        note(&edit(
            FROG,
            "dir: 1, period: 3, pattern: \"..##",
            "dir: -1, period: 1, pattern: \"..##"
        )),
        ""
    );
}
