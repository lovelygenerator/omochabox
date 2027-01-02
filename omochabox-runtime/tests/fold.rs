//! 整形ログの折りたたみ: `repeat` で同じ行から続けて同じ中身が出た区間を1行にまとめる。

use omochabox_runtime::cli::Entry;
use omochabox_runtime::{DebugText, Format};

/// n を数えるだけのルール。`add` は n に足し、n が 3 の倍数になったら `3` を出す。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Count {
    n: u32,
}

pub type Outcome = omochabox::Outcome<Count, u32>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn add(state: Count, k: u32) -> Outcome {
        let n = state.n + k;
        if n % 3 == 0 {
            Outcome::only_event(Count { n }, 3)
        } else {
            Outcome::unchanged(Count { n })
        }
    }

    /// n を 1 増やし、新しい n を出す(回ごとに数だけが変わる中身)。
    #[rule(command)]
    pub fn inc(state: Count) -> Outcome {
        let n = state.n + 1;
        Outcome::only_event(Count { n }, n)
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Count) -> Outcome {
        Outcome::unchanged(state)
    }
}

const GAME: Entry = Entry::new::<DebugText<rules::Rules>>("count");

#[test]
fn 同じ中身が続く区間は1回目だけ出して残りを折りたたむ() {
    omochabox::Lang::En.set();
    let log = GAME
        .render("add 0\nrepeat 7 add 1\n", Format::Text)
        .unwrap();
    // add 1 を7回: n = 1,2,…,7。3 と 6 でイベントが出るので、中身が変わる所で区切れる。
    // 1・2回目のように重なりが1回だけのときは折りたたまない(2回以上続くときだけ)
    assert!(!log.contains("same line"), "{log}");
    assert!(log.contains("> add 1  (line 2, 1/7)"), "{log}");
    assert!(log.contains("> add 1  (line 2, 2/7)"), "{log}");
    assert!(
        log.contains("> add 1  (line 2, 3/7)\n         ・3\n"),
        "{log}"
    );
    assert!(
        log.contains("> add 1  (line 2, 6/7)\n         ・3\n"),
        "{log}"
    );
}

#[test]
fn 長い繰り返しは1行に折りたたまれ_ステップ数の幅も出る() {
    omochabox::Lang::En.set();
    // 何も起きないステップは見出しも出さない
    let log = GAME.render("repeat 50 step\n", Format::Text).unwrap();
    assert_eq!(log, "");
    let log = GAME.render("repeat 50 @+1 add 3\n", Format::Text).unwrap();
    assert_eq!(
        log,
        "[step   1] > add 3  (line 1, 1/50)\n         ・3\n         … same line, 49 times (line 1, 2-50 of 50, step 2-50)\n"
    );
    let log = GAME.render("repeat 30 add 3\n", Format::Text).unwrap();
    assert_eq!(
        log,
        "[step   0] > add 3  (line 1, 1/30)\n         ・3\n         … same line, 29 times (line 1, 2-30 of 30)\n"
    );
}

#[test]
fn jsonl_は折りたたまず_何回目かを持つ() {
    let log = GAME.render("repeat 30 add 3\n", Format::JsonLines).unwrap();
    assert_eq!(
        log.lines()
            .filter(|l| l.contains(r#""type":"command""#))
            .count(),
        30
    );
    assert!(log.contains(r#""line":1,"iteration":30,"of":30,"#), "{log}");
    assert!(!log.contains("same line"));
}

#[test]
fn 数だけが一定の幅で変わる区間は最初と最後を出して間を折りたたむ() {
    omochabox::Lang::En.set();
    // 連番(1, 2, …, 6)は1回目と最後の回から復元できる
    let log = GAME.render("repeat 6 inc\n", Format::Text).unwrap();
    assert_eq!(
        log,
        "[step   0] > inc  (line 1, 1/6)\n         ・1\n         … line with steadily changing numbers, 4 times (line 1, 2-5 of 6)\n[step   0] > inc  (line 1, 6/6)\n         ・6\n"
    );
    // 間が1回だけなら折りたたまない
    let log = GAME.render("repeat 3 inc\n", Format::Text).unwrap();
    assert!(!log.contains("…"), "{log}");
    assert!(log.contains("・2"), "{log}");
}

#[test]
fn 区間の最後の回と_続く別の行は折りたたまない() {
    omochabox::Lang::En.set();
    // inc で 1,2,3,4 と増えた後に別の行の add 3
    let log = GAME.render("repeat 4 inc\nadd 3\n", Format::Text).unwrap();
    assert!(
        log.contains("… line with steadily changing numbers, 2 times (line 1, 2-3 of 4)"),
        "{log}"
    );
    assert!(
        log.contains("> inc  (line 1, 4/4)\n         ・4\n"),
        "{log}"
    );
    assert!(log.contains("> add 3  (line 2)"), "{log}");
}

#[test]
fn 時刻だけの行は進めるだけ() {
    omochabox::Lang::En.set();
    // `@T` / `@+N` だけの行は、そこまで進める(`@T step 0` と同じ)
    let log = GAME
        .render("@5\nadd 3\n@+2\nadd 3\n", Format::Text)
        .unwrap();
    assert!(log.contains("[step   5] > add 3  (line 2)"), "{log}");
    assert!(log.contains("[step   7] > add 3  (line 4)"), "{log}");
    let expanded = omochabox_runtime::scenario::expand::<rules::Rules>("@5\n").unwrap();
    assert_eq!(expanded, "@5 step 0\n");
}

/// 回ごとの数を、決まった並び(0・10^38・5)で出す。
#[omochabox::rules]
pub mod huge {
    use super::*;

    #[rule(command)]
    pub fn next(state: Count) -> omochabox::Outcome<Count, u128> {
        let shown = [0, 10u128.pow(38), 5][state.n as usize % 3];
        omochabox::Outcome::only_event(Count { n: state.n + 1 }, shown)
    }
}

#[test]
fn 大きな数が回ごとに変わっても折りたたみの計算があふれない() {
    let game = Entry::new::<DebugText<huge::Rules>>("huge");
    let log = game.render("repeat 3 next\n", Format::Text).unwrap();
    assert!(log.ends_with("・5\n"), "{log}");
    assert!(!log.contains("…"), "{log}");
}

#[test]
fn 日本語を選ぶと枠と誤りが日本語になり_jsonl_は変わらない() {
    use omochabox::Lang;
    let source = "repeat 50 @+1 add 3\n";
    let ja = |format| Lang::Ja.scope(|| GAME.render(source, format).unwrap());
    assert_eq!(
        ja(Format::Text),
        "[step   1] > add 3  (行1 1/50)\n         ・3\n         … 同じ行が 49 回(行1 2〜50/50、step 2〜50)\n"
    );
    let en = Lang::En.scope(|| GAME.render(source, Format::JsonLines).unwrap());
    assert_eq!(ja(Format::JsonLines), en);
    let e = GAME.render("add 1\nnope\n", Format::Text).unwrap_err();
    // 文は作ったときの言葉、行番号は表示するときの言葉で出る
    assert!(Lang::Ja.scope(|| e.to_string()).starts_with("2行目: "));
    let e = Lang::Ja.scope(|| GAME.render("nope\n", Format::Text).unwrap_err().to_string());
    assert_eq!(e, "1行目: コマンド「nope」は不明です");
}
