//! `#[derive(Arg)]`と `#[rule(command, staging)]`。

use omochabox::{Arg, ParseKeyError, RuleSet};

#[derive(Clone, Copy, PartialEq, Eq, Arg)]
#[arg(what = "難易度")]
pub enum Difficulty {
    Casual,
    IceMage,
    #[arg(name = "hard")]
    Veteran,
}

#[derive(Clone, Copy, PartialEq, Eq, Arg)]
pub enum Side {
    Left,
    Right,
}

#[test]
fn 名前の既定は列挙子名の_snake_case() {
    assert_eq!(Difficulty::Casual.arg_name(), "casual");
    assert_eq!(Difficulty::IceMage.to_string(), "ice_mage");
    assert_eq!(Difficulty::Veteran.arg_name(), "hard");
}

#[test]
fn 名前から読めて書き出しと往復する() {
    for d in Difficulty::ALL {
        assert_eq!(d.to_string().parse::<Difficulty>(), Ok(*d));
    }
    assert_eq!(
        Difficulty::ALL,
        &[Difficulty::Casual, Difficulty::IceMage, Difficulty::Veteran]
    );
}

#[test]
fn 読めない名前は何を読もうとしたかを返す() {
    assert_eq!(
        "veteran".parse::<Difficulty>(),
        Err(ParseKeyError {
            what: "難易度",
            input: "veteran".to_string()
        })
    );
    assert_eq!("up".parse::<Side>().unwrap_err().what, "Side");
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Board(u32);

pub type Outcome = omochabox::Outcome<Board, Side>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn push(state: Board, side: Side) -> Outcome {
        Outcome::only_event(Board(state.0 + 1), side)
    }

    /// 局面を作る仕込み
    #[rule(command, staging)]
    pub fn set(state: Board, value: u32) -> Outcome {
        let _ = state;
        Outcome::unchanged(Board(value))
    }
}

#[test]
fn 列挙の引数を台本の書式で読み書きできる() {
    let command = rules::Rules::parse_command("push", &["right"]).unwrap();
    assert_eq!(command, rules::Command::Push { side: Side::Right });
    assert_eq!(rules::Rules::format_command(&command), "push right");
    assert!(rules::Rules::parse_command("push", &["up"]).is_err());
}

#[test]
fn 仕込みのコマンドには印が付く() {
    let staging: Vec<(&str, bool)> = <rules::Rules as RuleSet>::COMMANDS
        .iter()
        .map(|c| (c.name, c.staging))
        .collect();
    assert_eq!(staging, [("push", false), ("set", true)]);
}

/// 別名: 読むときだけ受け付け、書き出しは名前。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "陣営")]
pub enum Camp {
    #[arg(alias = "青", alias = "b")]
    Blue,
    #[arg(alias = "赤")]
    Red,
}

#[test]
fn 列挙子の別名で読め_書き出しは名前() {
    assert_eq!("青".parse::<Camp>().unwrap(), Camp::Blue);
    assert_eq!("b".parse::<Camp>().unwrap(), Camp::Blue);
    assert_eq!("red".parse::<Camp>().unwrap(), Camp::Red);
    assert_eq!(Camp::Blue.to_string(), "blue");
    assert_eq!(format!("{:?}", Camp::Red), "red");
    assert!("緑".parse::<Camp>().is_err());
}

/// 接頭辞つきの番号。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, omochabox::Arg)]
#[arg(prefix = "u", what = "ユニット")]
pub struct UnitId(pub u32);

#[test]
fn 番号は接頭辞つきでもなしでも読め_接頭辞つきで書き出す() {
    assert_eq!("u3".parse::<UnitId>().unwrap(), UnitId(3));
    assert_eq!("12".parse::<UnitId>().unwrap(), UnitId(12));
    assert_eq!(UnitId(7).to_string(), "u7");
    assert_eq!(format!("{:?}", UnitId(7)), "u7");
    for bad in ["", "u", "x3", "u-1", "+3", "u 3", "u99999999999"] {
        let e = bad.parse::<UnitId>().unwrap_err();
        assert_eq!(e.what, "ユニット", "{bad}");
    }
}

/// 内部 0 始まり・表記 1 始まり・上限つきの番号(席)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(prefix = "p", offset = 1, max = SEATS, what = "席")]
pub struct Seat(u8);

const SEATS: usize = 4;

#[test]
fn 番号は表記をずらし_範囲の外と先頭の0を読まない() {
    assert_eq!("p1".parse::<Seat>().unwrap(), Seat(0));
    assert_eq!("4".parse::<Seat>().unwrap(), Seat(3));
    assert_eq!(Seat(2).to_string(), "p3");
    assert_eq!(format!("{:?}", Seat(0)), "p1");
    for bad in ["p0", "p5", "p01", "0"] {
        assert!(bad.parse::<Seat>().is_err(), "{bad}");
    }
    assert!("u03".parse::<UnitId>().is_err());
    assert_eq!("u0".parse::<UnitId>().unwrap(), UnitId(0));
}

/// 値を包む列挙子(役割)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "役割")]
pub enum Role {
    #[arg(alias = "観戦")]
    Spectator,
    Seat(Seat),
}

#[test]
fn 値を包む列挙子は中身の表記で読み書きする() {
    assert_eq!("spectator".parse::<Role>().unwrap(), Role::Spectator);
    assert_eq!("観戦".parse::<Role>().unwrap(), Role::Spectator);
    assert_eq!("p2".parse::<Role>().unwrap(), Role::Seat(Seat(1)));
    assert_eq!(Role::Seat(Seat(3)).to_string(), "p4");
    assert_eq!(format!("{:?}", Role::Spectator), "spectator");
    let e = "p9".parse::<Role>().unwrap_err();
    assert_eq!((e.what, e.input.as_str()), ("役割", "p9"));
}
