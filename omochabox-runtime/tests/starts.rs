//! 名前つきの開始局面: `Starts`・台本の `#!from`・CLI の `--from`・`Coverage::starts`。

use omochabox::{Outcome, RuleSet};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::testing::Coverage;
use omochabox_runtime::{DebugText, Format, Narrate, Starts};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Count(u32);

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn add(state: Count, n: u32) -> Outcome<Count, u32> {
        Outcome::only_event(Count(state.0 + n), state.0 + n)
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Count) -> Outcome<Count, u32> {
        Outcome::unchanged(state)
    }
}

/// 開始局面を持つ表示。
pub struct Text;

impl Narrate for Text {
    type Rules = rules::Rules;
    const STEP: &'static str = "step";
    fn event(event: &u32) -> String {
        format!("n={event}")
    }
    fn state(state: &Count) -> Vec<String> {
        vec![format!("Count {}", state.0)]
    }
}

impl Starts for Text {
    const STARTS: &'static [&'static str] = &["ten", "late"];
    fn start(name: &str) -> Option<Count> {
        match name {
            "ten" => Some(Count(10)),
            // 局面はゲーム側の関数で作る(ここではコマンドを順に当てる)
            "late" => Some((1..=4).fold(Count(0), |s, n| {
                rules::Rules::handle(s, rules::Command::Add { n }).state
            })),
            _ => None,
        }
    }
}

const WITH: Entry = Entry::new::<Text>("count").starts::<Text>();
const WITHOUT: Entry = Entry::new::<DebugText<rules::Rules>>("count");

#[test]
fn 台本の先頭の_from_で開始局面から始める() {
    let log = WITH
        .render(
            "# コメントは前にあってよい\n#!from ten\nadd 1\nshow\n",
            Format::Text,
        )
        .unwrap();
    assert!(log.contains("n=11"), "{log}");
    assert!(log.contains("Count 11"), "{log}");
    let log = WITH.render("#!from late\nshow\n", Format::Text).unwrap();
    assert!(log.contains("Count 10"), "{log}");
    // なければ Default
    let log = WITH.render("add 1\n", Format::Text).unwrap();
    assert!(log.contains("n=1"), "{log}");
}

#[test]
fn cli_の_from_でも選べ_台本と違えばエラー() {
    let log = WITH
        .render_from("add 1\n", Format::Text, Some("ten"))
        .unwrap();
    assert!(log.contains("n=11"), "{log}");
    assert!(WITH
        .render_from("#!from ten\nadd 1\n", Format::Text, Some("ten"))
        .is_ok());
    let e = WITH
        .render_from("#!from ten\nadd 1\n", Format::Text, Some("late"))
        .unwrap_err();
    assert_eq!(e.line, 1);
}

#[test]
fn from_の誤りは行番号つきのエラー() {
    let err = |src: &str| WITH.render(src, Format::Text).unwrap_err();
    let e = err("add 1\n#!from ten\n");
    assert_eq!(e.line, 2, "操作の後: {}", e.message);
    assert_eq!(err("#!from ten\n#!from late\n").line, 2);
    assert_eq!(err("#!from\n").line, 1);
    assert_eq!(err("#!from a b\n").line, 1);
    let e = err("\n#!from nowhere\n");
    assert_eq!(e.line, 2);
    assert!(e.message.contains("ten / late"), "{}", e.message);
    // 開始局面を登録していないルール集合
    let e = WITHOUT.render("#!from ten\n", Format::Text).unwrap_err();
    assert!(e.message.contains("Entry::starts"), "{}", e.message);
}

#[test]
fn 展開と一覧に開始局面が残る() {
    omochabox::Lang::En.set();
    assert_eq!(
        WITH.expand("#!from ten\nrepeat 2 add 1\n").unwrap(),
        "#!from ten\nadd 1\nadd 1\n"
    );
    assert!(
        WITH.describe().contains("starting positions"),
        "{}",
        WITH.describe()
    );
    assert!(WITH.describe().contains("  late\n"));
    assert!(!WITHOUT.describe().contains("starting positions"));
}

#[test]
fn coverage_も開始局面から台本を数える() {
    let mut cover = Coverage::<rules::Rules>::new()
        .starts::<Text>()
        .labeler(|n| (*n >= 10).then(|| "big".to_string()));
    cover.run_scenario("#!from ten\nadd 1\n").unwrap();
    cover.assert_labels(&["big"]);
    // 登録していなければエラー
    assert!(Coverage::<rules::Rules>::new()
        .run_scenario("#!from ten\n")
        .is_err());
}
