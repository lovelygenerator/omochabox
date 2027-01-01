//! `RuleSet` の既定の実装(`step`・`is_staging`・`parse_line`)。

use omochabox::{Outcome, ParseCommandError, RuleSet};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counter {
    pub n: u32,
    pub note: String,
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn add(state: Counter, by: u32) -> Outcome<Counter, String> {
        let mut state = state;
        state.n += by;
        Outcome::only_event(state, format!("add {by}"))
    }

    #[rule(command, staging)]
    pub fn label(state: Counter, text: String) -> Outcome<Counter, String> {
        let mut state = state;
        state.note = text;
        Outcome::unchanged(state)
    }

    #[rule(on_step, order = 2)]
    pub fn double(state: Counter) -> Outcome<Counter, String> {
        let mut state = state;
        state.n *= 2;
        Outcome::only_event(state, "double".to_string())
    }

    #[rule(on_step, order = 1)]
    pub fn inc(state: Counter) -> Outcome<Counter, String> {
        let mut state = state;
        state.n += 1;
        Outcome::only_event(state, "inc".to_string())
    }
}

use rules::{Command, Rules};

#[test]
fn step_は_on_step_を順に適用して出来事をつなげる() {
    let out = Rules::step(Counter {
        n: 3,
        ..Counter::default()
    });
    assert_eq!(out.state.n, 8, "(3 + 1) * 2");
    assert_eq!(out.events, ["inc", "double"]);
}

#[test]
fn is_staging_は仕込みのコマンドだけ真() {
    assert!(Rules::is_staging(&Command::Label {
        text: "x".to_string()
    }));
    assert!(!Rules::is_staging(&Command::Add { by: 1 }));
}

#[test]
fn parse_line_は_format_command_の逆() {
    for command in [
        Command::Add { by: 7 },
        Command::Label {
            text: "空白 と \"引用符\"".to_string(),
        },
    ] {
        let line = Rules::format_command(&command);
        let back = Rules::parse_line(&line).unwrap();
        assert_eq!(format!("{back:?}"), format!("{command:?}"), "{line}");
    }
}

#[test]
fn parse_line_は読めない行を型つきのエラーで返す() {
    assert_eq!(Rules::parse_line("   "), Err(ParseCommandError::EmptyLine));
    assert!(matches!(
        Rules::parse_line("label \"閉じない"),
        Err(ParseCommandError::BadLine(_))
    ));
    assert!(matches!(
        Rules::parse_line("nope 1"),
        Err(ParseCommandError::UnknownCommand(_))
    ));
}
