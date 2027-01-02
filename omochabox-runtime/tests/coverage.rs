//! `Coverage` の入口(台本の実行・手書きのイベント・遊び手の実行)と、列挙から作る期待の一覧。

use omochabox::{Arg, Outcome, Status};
use omochabox_runtime::testing::{Coverage, Fuzz};

#[derive(Clone, Copy, PartialEq, Eq, Arg)]
pub enum Color {
    Red,
    Blue,
    DeepGreen,
}

#[derive(Clone, Debug, Default)]
pub struct Bag {
    picked: u32,
}

#[derive(Clone, Debug)]
pub enum Event {
    Picked { color: Color },
    Full,
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn pick(state: Bag, color: Color) -> Outcome<Bag, Event> {
        if state.picked >= 3 {
            return Outcome::only_event(state, Event::Full);
        }
        Outcome::only_event(
            Bag {
                picked: state.picked + 1,
            },
            Event::Picked { color },
        )
    }

    #[rule(status)]
    pub fn status(state: &Bag) -> Status {
        if state.picked >= 3 {
            Status::finished("full")
        } else {
            Status::Running
        }
    }
}

fn colors() -> Coverage<rules::Rules> {
    Coverage::<rules::Rules>::new().labeler(|e| match e {
        Event::Picked { color } => Some(format!("{color:?}")),
        Event::Full => None,
    })
}

#[test]
fn 台本を実行してコマンドとイベントのラベルと決着を数える() {
    let mut cover = colors();
    cover
        .run_scenario("pick red\npick deep_green\npick red\npick blue\n")
        .unwrap();
    assert_eq!(cover.command_count("pick"), 4);
    assert_eq!(cover.label_count("red"), 2);
    assert_eq!(cover.label_count("deep_green"), 1);
    assert_eq!(
        cover.label_count("blue"),
        0,
        "満杯の後の pick は Full なので数えない"
    );
    cover.assert_results(&["full"]);
}

#[test]
fn 手書きのイベントと遊び手の実行と台本を足し合わせて_列挙の全部の値を確かめる() {
    let mut cover = colors();
    cover.run_scenario("pick red\n").unwrap();
    cover.add_events(&[Event::Picked { color: Color::Blue }]);
    let runs = Fuzz::<rules::Rules>::new()
        .seeds([1])
        .steps(5)
        .command(|_, _| rules::Command::Pick {
            color: Color::DeepGreen,
        })
        .run();
    cover.add_runs(&runs);
    cover.assert_labels_each(Color::ALL, |c| c.arg_name().to_string());
    cover.assert_all_commands();
}

#[test]
#[should_panic(expected = "labels that never appeared")]
fn 列挙の値が出なければ教える() {
    omochabox::Lang::En.set();
    let mut cover = colors();
    cover.run_scenario("pick red\n").unwrap();
    cover.assert_labels_each(Color::ALL, |c| c.arg_name().to_string());
}

#[test]
fn ラベルの関数がなければイベントは数えない() {
    let mut cover = Coverage::<rules::Rules>::new();
    cover.run_scenario("pick red\n").unwrap();
    cover.add_events(&[Event::Picked { color: Color::Blue }]);
    assert_eq!(cover.label_count("red") + cover.label_count("blue"), 0);
    assert_eq!(cover.command_count("pick"), 1);
}
