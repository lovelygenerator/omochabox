//! 行動駆動のゲームの時計(`#[rule(clock)]`)。

use omochabox::Status;
use omochabox_runtime::cli::{describe, Entry};
use omochabox_runtime::{DebugText, Format};

/// 1コマンド = 1ターンのゲーム。`on_step` を持たない。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Walk {
    pub turn: u64,
}

pub type Outcome = omochabox::Outcome<Walk, u64>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn walk(state: Walk) -> Outcome {
        let turn = state.turn + 1;
        Outcome::only_event(Walk { turn }, turn)
    }

    #[rule(command, staging)]
    pub fn warp(state: Walk, turn: u64) -> Outcome {
        let _ = state;
        Outcome::unchanged(Walk { turn })
    }

    #[rule(status)]
    pub fn status(_: &Walk) -> Status {
        Status::awaiting()
    }

    #[rule(clock)]
    pub fn clock(state: &Walk) -> Option<u64> {
        Some(state.turn)
    }
}

type Text = DebugText<rules::Rules>;

#[test]
fn 時計があればログの見出しはゲームの時刻になる() {
    omochabox::Lang::En.set();
    let entry = Entry::new::<Text>("walk");
    let log = entry
        .render("walk\nwalk\nwarp 40\nwalk\n", Format::Text)
        .unwrap();
    assert_eq!(
        log,
        "[step   0] > walk  (line 1)\n         ・1\n\
         [step   1] > walk  (line 2)\n         ・2\n\
         [step   2] > warp 40  (line 3)\n\
         [step  40] > walk  (line 4)\n         ・41\n"
    );
}

#[test]
fn jsonl_にはステップ数と時刻の両方が出る() {
    let entry = Entry::new::<Text>("walk");
    let log = entry.render("walk\n", Format::JsonLines).unwrap();
    assert!(
        log.starts_with(r#"{"type":"command","line":1,"tick":0,"clock":0,"text":"walk"}"#),
        "{log}"
    );
    assert!(log.contains(r#""tick":0,"clock":1,"text":"1""#), "{log}");
}

/// `#[rule(clock)]` を宣言しないルール集合(ほかは `rules` と同じ)。
#[omochabox::rules]
pub mod plain {
    use super::*;

    #[rule(command)]
    pub fn walk(state: Walk) -> Outcome {
        let turn = state.turn + 1;
        Outcome::only_event(Walk { turn }, turn)
    }
}

#[test]
fn 時計を宣言しなければ従来どおりステップ数を出す() {
    let entry = Entry::new::<DebugText<plain::Rules>>("plain");
    let log = entry.render("walk\nwalk\n", Format::JsonLines).unwrap();
    assert!(!log.contains("clock"), "{log}");
}

#[test]
fn コマンドの一覧では仕込みを分けて出す() {
    omochabox::Lang::En.set();
    assert_eq!(
        describe::<Text>(),
        "commands:\n  walk\nstaging commands (to build positions for scripts and tests):\n  warp turn\nrules applied every step (step):\n"
    );
}
