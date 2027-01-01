//! 引数の書式(K-11・K-50・4 章)と、コマンドの文字列化の往復。

use game_boardgame_frontier::frontier::rules::{Command, Rules};
use game_boardgame_frontier::frontier::{
    Bundle, EdgeId, HexId, Layout, PlanKind, Resource, Seat, VertexId, Victim,
};
use omochabox::split_line;
use omochabox::RuleSet;

fn parse_line(line: &str) -> Command {
    let words = split_line(line).unwrap();
    let args: Vec<&str> = words[1..].iter().map(|s| s.as_str()).collect();
    Rules::parse_command(&words[0], &args).unwrap_or_else(|e| panic!("{line}: {e}"))
}

#[test]
fn 資源の組は資源の順に書き_順は自由に読める() {
    let b: Bundle = "copper=1,salt=2".parse().unwrap();
    assert_eq!(b, Bundle([2, 0, 0, 0, 1]));
    assert_eq!(b.to_string(), "salt=2,copper=1");
    assert_eq!("-".parse::<Bundle>().unwrap(), Bundle::EMPTY);
    assert_eq!(Bundle::EMPTY.to_string(), "-");
    assert_eq!(
        "water=20".parse::<Bundle>().unwrap().get(Resource::Water),
        20
    );
}

#[test]
fn 資源の組の誤りは読めない() {
    for bad in [
        "",
        "salt=0",
        "salt=21",
        "salt=1,salt=2",
        "gold=1",
        "salt= 1",
        "salt=1, spice=1",
        "salt",
        "salt=01",
        "salt=1,",
        "Salt=1",
    ] {
        assert!(bad.parse::<Bundle>().is_err(), "{bad:?} が読めてしまう");
    }
}

#[test]
fn 識別子は接頭辞と1以上の整数_範囲の外も読める() {
    assert_eq!("v12".parse::<VertexId>().unwrap(), VertexId(12));
    assert_eq!("e72".parse::<EdgeId>().unwrap().index(), Some(71));
    assert_eq!("v99".parse::<VertexId>().unwrap().index(), None);
    assert_eq!("h5".parse::<HexId>().unwrap().to_string(), "h5");
    // 数字だけでも読める(接頭辞つきの番号の共通の規約)
    assert_eq!("12".parse::<HexId>().unwrap(), HexId(12));
    for bad in ["v0", "v", "e-1", "h05", "x3", "v1a"] {
        assert!(bad.parse::<VertexId>().is_err() || !bad.starts_with('v'));
        assert!(bad.parse::<HexId>().is_err());
    }
    assert!("v0".parse::<VertexId>().is_err());
}

#[test]
fn 奪う相手は席か_none() {
    assert_eq!("none".parse::<Victim>().unwrap(), Victim::Nobody);
    assert_eq!("p3".parse::<Victim>().unwrap(), Victim::Seat(Seat::P3));
    assert!("p5".parse::<Victim>().is_err());
    assert!("p5".parse::<Seat>().is_err());
}

#[test]
fn 全コマンドが文字列化して読み戻せる() {
    let cards: Bundle = "salt=2,copper=2".parse().unwrap();
    let commands = vec![
        Command::Setup {
            seat: Seat::P2,
            players: 3,
            seed: 0,
            layout: Layout::Random,
            target: 12,
            max_turns: 200,
        },
        Command::Camp {
            seat: Seat::P1,
            at: VertexId(12),
        },
        Command::Trail {
            seat: Seat::P1,
            at: EdgeId(30),
        },
        Command::Town {
            seat: Seat::P4,
            at: VertexId(99),
        },
        Command::Buy { seat: Seat::P1 },
        Command::Roll { seat: Seat::P1 },
        Command::Discard {
            seat: Seat::P3,
            cards,
        },
        Command::Raid {
            seat: Seat::P1,
            at: HexId(5),
            victim: Victim::Seat(Seat::P3),
        },
        Command::Raid {
            seat: Seat::P1,
            at: HexId(5),
            victim: Victim::Nobody,
        },
        Command::Guard { seat: Seat::P1 },
        Command::Paving { seat: Seat::P1 },
        Command::Plenty {
            seat: Seat::P1,
            cards: "spice=1,water=1".parse().unwrap(),
        },
        Command::Hoard {
            seat: Seat::P1,
            resource: Resource::Cloth,
        },
        Command::Offer {
            seat: Seat::P1,
            give: cards,
            get: Bundle::EMPTY,
        },
        Command::Accept { seat: Seat::P2 },
        Command::Reject { seat: Seat::P2 },
        Command::Deal {
            seat: Seat::P1,
            partner: Seat::P2,
        },
        Command::Withdraw { seat: Seat::P1 },
        Command::Bank {
            seat: Seat::P1,
            give: Resource::Copper,
            get: Resource::Salt,
        },
        Command::Pass { seat: Seat::P1 },
        Command::Grant {
            seat: Seat::P2,
            cards,
        },
        Command::Rig { a: 3, b: 4 },
        Command::Stack {
            kind: PlanKind::Monument,
        },
    ];
    for c in commands {
        let line = Rules::format_command(&c);
        assert_eq!(parse_line(&line), c, "{line}");
    }
    assert_eq!(
        Rules::format_command(&parse_line("discard p3 copper=2,salt=2")),
        "discard p3 salt=2,copper=2"
    );
    assert_eq!(
        Rules::format_command(&parse_line("raid p1 h5 none")),
        "raid p1 h5 none"
    );
}
