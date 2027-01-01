//! 引数の読み書き: 型ごとの読み方、エラー、`format_command` と `parse_command` の往復。

use notes::rules::{self, Command, Rules};
use notes::{Board, Event, Mode};
use omochabox::{split_line, ParseCommandError, RuleSet};
use omochabox_runtime::{Runtime, ValueRuntime};

/// 1行(台本・通信の書式)からコマンドを読む。
fn parse_line(line: &str) -> Result<Command, ParseCommandError> {
    let words = split_line(line).unwrap();
    let (name, args) = words.split_first().unwrap();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    rules::Rules::parse_command(name, &args)
}

#[test]
fn 数と列挙と文字列の引数を読める() {
    assert_eq!(
        parse_line("move_by 3 -2").unwrap(),
        Command::MoveBy { dx: 3, dy: -2 }
    );
    assert_eq!(
        parse_line("set_mode shout").unwrap(),
        Command::SetMode { mode: Mode::Shout }
    );
    // 空白を含む文字列は引用符で囲む
    assert_eq!(
        parse_line(r#"post "hello world""#).unwrap(),
        Command::Post {
            text: "hello world".into()
        }
    );
    // 引数なしのコマンド
    assert_eq!(parse_line("clear").unwrap(), Command::Clear);
}

#[test]
fn 読めない入力は理由つきのエラーになる() {
    assert!(matches!(
        parse_line("fly"),
        Err(ParseCommandError::UnknownCommand(name)) if name == "fly"
    ));
    assert!(matches!(
        parse_line("move_by 1"),
        Err(ParseCommandError::WrongArgCount {
            command: "move_by",
            expected: 2,
            got: 1
        })
    ));
    let err = parse_line("move_by 1 x").unwrap_err();
    assert!(
        matches!(&err, ParseCommandError::BadArg { param: "dy", value, .. } if value == "x"),
        "{err:?}"
    );
    // 独自の型のエラー文言(`ParseKeyError`)がそのまま理由になる
    let err = parse_line("set_mode whisper").unwrap_err();
    assert!(err.to_string().contains("whisper"), "{err}");
}

#[test]
fn 書き出した1行は読み戻すと元のコマンドになる() {
    let texts = [
        "hello",
        "hello world",
        "",
        r#"say "hi""#,
        r"back\slash",
        "# not a comment",
        "全角 の 空白",
    ];
    for text in texts {
        let command = Command::Post { text: text.into() };
        let line = Rules::format_command(&command);
        assert_eq!(parse_line(&line).unwrap(), command, "行: {line}");
    }
    for command in [
        Command::SetMode { mode: Mode::Plain },
        Command::MoveBy { dx: -5, dy: 7 },
        Command::Clear,
    ] {
        let line = Rules::format_command(&command);
        assert_eq!(parse_line(&line).unwrap(), command, "行: {line}");
    }
}

#[test]
fn 空白を含む文字列は引用符つきの1行になる() {
    let command = Command::Post {
        text: "hello world".into(),
    };
    assert_eq!(Rules::format_command(&command), r#"post "hello world""#);
}

#[test]
fn 読んだコマンドで状態が変わる() {
    let mut rt = ValueRuntime::<Rules>::default();
    for line in [
        r#"post "good morning""#,
        "set_mode shout",
        r#"post "good night""#,
        "move_by 2 3",
    ] {
        rt.command(parse_line(line).unwrap());
    }
    assert_eq!(
        rt.state(),
        &Board {
            notes: vec!["good morning".into(), "GOOD NIGHT".into()],
            mode: Mode::Shout,
            cursor: (2, 3),
        }
    );
    let events = rt.command(Command::Clear);
    assert_eq!(events, vec![Event::Cleared { count: 2 }]);
}
