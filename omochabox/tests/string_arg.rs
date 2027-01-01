//! コマンドの引数に `Copy` でない型(`String`)を使えること。
//! 空白や引用符を含む文字列も、`format_command` → `split_line` → `parse_command` で元に戻る。

use omochabox::{split_line, RuleSet};

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Board {
    title: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    Renamed(String),
}

pub type Outcome = omochabox::Outcome<Board, Event>;

#[omochabox::rules]
pub mod board {
    use super::*;

    #[rule(command)]
    pub fn rename(state: Board, title: String) -> Outcome {
        let _ = state;
        Outcome::only_event(
            Board {
                title: title.clone(),
            },
            Event::Renamed(title),
        )
    }

    #[rule(command)]
    pub fn tag(state: Board, key: String, value: u32) -> Outcome {
        let _ = (key, value);
        Outcome::unchanged(state)
    }
}

fn roundtrip(command: &board::Command) -> board::Command {
    let line = board::Rules::format_command(command);
    let words = split_line(&line).unwrap();
    let args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
    board::Rules::parse_command(&words[0], &args).unwrap()
}

#[test]
fn 文字列の引数を持つコマンドを使える() {
    let command = board::Command::Rename {
        title: "初めての 盤面".to_string(),
    };
    let out = <board::Rules as RuleSet>::handle(Board::default(), command.clone());
    assert_eq!(out.state.title, "初めての 盤面");
    assert_eq!(
        out.events,
        vec![Event::Renamed("初めての 盤面".to_string())]
    );
}

#[test]
fn 空白や引用符を含む文字列の引数も文字列化して読み直すと元に戻る() {
    for title in [
        "plain",
        "",
        "two words",
        r#"say "hi""#,
        r"back\slash",
        "#hash",
        "one\ntwo\r\nthree",
    ] {
        let command = board::Command::Rename {
            title: title.to_string(),
        };
        assert_eq!(roundtrip(&command), command, "{title:?}");
    }
    let command = board::Command::Tag {
        key: "a b".to_string(),
        value: 7,
    };
    assert_eq!(board::Rules::format_command(&command), r#"tag "a b" 7"#);
    assert_eq!(roundtrip(&command), command);
}
