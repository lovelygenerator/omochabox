//! ルールを1つずつ確かめる(ID は SPEC.md)。

use game_boardgame_gomoku::bot::{Style, ROSTER};
use game_boardgame_gomoku::gomoku::rules::{Command, Rules};
use game_boardgame_gomoku::gomoku::{
    Board, End, Event, Foul, Gomoku, Ignore, Layout, Point, Reason, Rule, Side,
};
use omochabox::{Arg, Rng};
use omochabox_bot::{ask, Npc};
use omochabox_runtime::testing::{assert_round_trip, Driver};

fn pt(s: &str) -> Point {
    s.parse().unwrap()
}

fn list(s: &str) -> Vec<Point> {
    s.split_whitespace().map(pt).collect()
}

fn board(black: &str, white: &str) -> Board {
    let mut b = Board::default();
    for (side, points) in [(Side::Black, black), (Side::White, white)] {
        for at in list(points) {
            b = b.placed(side, at);
        }
    }
    b
}

fn driver(board: Board, rule: Rule, turn: Side) -> Driver<'static, Rules> {
    let mut d = Driver::<Rules>::new(Gomoku::default());
    d.command(Command::Setup {
        layout: Layout(board),
        rule,
        turn,
    });
    d
}

/// 仕様: K-03・K-04。名前・黒・白・置く所・禁じ手
#[test]
fn 禁じ手になる形とならない形() {
    use Foul::{DoubleFour, DoubleThree, Overline};
    let cases = [
        ("三三", "f8 g8 h6 h7", "", "h8", Some(DoubleThree)),
        (
            "飛び三を含む三三",
            "e8 g8 h6 h7",
            "",
            "h8",
            Some(DoubleThree),
        ),
        (
            "片方の端が止まった三は三でない",
            "f8 g8 h6 h7",
            "e8",
            "h8",
            None,
        ),
        ("四三は打てる", "e8 f8 g8 h6 h7", "", "h8", None),
        ("四四", "e8 f8 g8 h5 h6 h7", "", "h8", Some(DoubleFour)),
        (
            "端が止まっても四は四",
            "e8 f8 g8 h5 h6 h7",
            "d8 h4",
            "h8",
            Some(DoubleFour),
        ),
        ("1つの線の四四", "d8 f8 g8 j8", "", "h8", Some(DoubleFour)),
        (
            "1つの線の四四(2つずつ3組)",
            "c8 d8 f8 i8 j8",
            "",
            "g8",
            Some(DoubleFour),
        ),
        ("長連", "d8 e8 f8 h8 i8", "", "g8", Some(Overline)),
        (
            "五と長連が同時なら五",
            "d8 e8 f8 h8 i8 g4 g5 g6 g7",
            "",
            "g8",
            None,
        ),
        (
            "五と四四が同時なら五",
            "d8 e8 f8 g8 h5 h6 h7 i7 j6 k5",
            "",
            "h8",
            None,
        ),
    ];
    for (name, black, white, at, foul) in cases {
        assert_eq!(board(black, white).foul(pt(at)), foul, "{name}");
    }
}

/// 仕様: K-04(達四にする1手が禁じ手なら、その三は数えない)
#[test]
fn 達四にできない三は三三に数えない() {
    // 横の三は g8・h8・i8。達四にする f8 と j8 の両方が、縦の長連で禁じ手になる
    let column = |c: char| format!("{c}5 {c}6 {c}7 {c}9 {c}10");
    let cross = "h6 h7 g8 i8";
    assert_eq!(board(cross, "").foul(pt("h8")), Some(Foul::DoubleThree));
    let black = format!("{cross} {} {}", column('f'), column('j'));
    let b = board(&black, "");
    assert_eq!(b.foul(pt("f8")), Some(Foul::Overline));
    assert_eq!(b.foul(pt("j8")), Some(Foul::Overline));
    assert_eq!(b.foul(pt("h8")), None);
}

/// 仕様: R-010・K-02
#[test]
fn 六つ並びは_禁じ手ありの黒だけ勝ちにならない() {
    let stones = "d8 e8 f8 h8 i8";
    for (rule, side, wins) in [
        (Rule::Free, Side::Black, true),
        (Rule::Free, Side::White, true),
        (Rule::Renju, Side::Black, false),
        (Rule::Renju, Side::White, true),
    ] {
        let b = match side {
            Side::Black => board(stones, ""),
            Side::White => board("", stones),
        };
        let mut d = driver(b, rule, side);
        d.line("place g8");
        let winner = d.state().end.and_then(|e| e.winner);
        assert_eq!(winner, wins.then_some(side), "{rule} {side}");
    }
}

/// 仕様: R-010(禁じ手は黒だけ。白と、禁じ手なしの黒は置ける)
#[test]
fn 三三は_禁じ手ありの黒だけ置けない() {
    let stones = "f8 g8 h6 h7";
    let foul = [Event::Ignored {
        reason: Ignore::DoubleThree,
    }];
    let mut d = driver(board(stones, ""), Rule::Renju, Side::Black);
    assert_eq!(d.state().fouls(), list("h8"));
    assert_eq!(d.line("place h8"), foul);
    assert_eq!(d.state().turn, Side::Black, "手番は移らない");
    for (b, rule, side) in [
        (board(stones, ""), Rule::Free, Side::Black),
        (board("", stones), Rule::Renju, Side::White),
    ] {
        let mut d = driver(b, rule, side);
        assert!(d.state().fouls().is_empty());
        assert_eq!(d.line("place h8"), [Event::Placed { side, at: pt("h8") }]);
    }
}

/// 仕様: R-010(1手で2本並んだら、両方の交点を1回ずつ報告する)
#[test]
fn 二本同時に並べると両方の交点が出る() {
    let b = board("d8 e8 f8 g8 h4 h5 h6 h7", "");
    let mut d = driver(b, Rule::Free, Side::Black);
    let events = d.line("place h8").to_vec();
    let [_, Event::Lined { points, .. }, Event::Finished { .. }] = &events[..] else {
        panic!("{events:?}");
    };
    assert_eq!(*points, list("d8 e8 f8 g8 h8 h7 h6 h5 h4"));
}

/// 仕様: R-001
#[test]
fn 設定は石を置く前だけ変えられる() {
    let mut d = Driver::<Rules>::new(Gomoku::default());
    assert_eq!(d.state().rule, Rule::Free, "既定は禁じ手なし");
    d.lines(["start renju", "start free", "start renju", "place h8"]);
    assert_eq!(
        d.line("start free"),
        [Event::Ignored {
            reason: Ignore::Started
        }]
    );
    assert_eq!(d.state().rule, Rule::Renju);
}

/// 仕様: R-012(空きが残っていても、黒の禁じ手だけなら引き分け)
#[test]
fn 残りが全部禁じ手なら引き分け() {
    // 縦横斜めのどこにも3つ以上続かない盤で、8行目だけ黒を6つ並ぶ形にする
    let mut b = Board::default();
    for (i, at) in Board::points().enumerate() {
        let (x, y) = (i % 15, i / 15);
        let black = if y == 7 && (3..9).contains(&x) {
            true
        } else {
            (x + 2 * y) / 2 % 2 == 0 && y != 7
        };
        if at != pt("g8") {
            b = b.placed(if black { Side::Black } else { Side::White }, at);
        }
    }
    assert_eq!(b.foul(pt("g8")), Some(Foul::Overline));
    let draw = Some(End {
        winner: None,
        reason: Reason::NoMoves,
    });
    assert_eq!(
        driver(b.clone(), Rule::Renju, Side::Black).state().end,
        draw
    );
    assert_eq!(driver(b, Rule::Renju, Side::White).state().end, None);
}

/// 仕様: R-020
#[test]
fn 投了した側が負ける() {
    let mut d = Driver::<Rules>::new(Gomoku::default());
    d.lines(["place h8", "resign"]);
    assert_eq!(d.state().end.unwrap().winner, Some(Side::Black));
}

#[test]
fn 交点と並びは書いて読み戻せる() {
    for at in Board::points() {
        assert_eq!(pt(&at.to_string()), at);
    }
    for bad in ["", "h", "p1", "a0", "a16", "a01", "A1", "a111", "あ"] {
        assert!(bad.parse::<Point>().is_err(), "{bad}");
    }
    let rows = |row: &str| vec![row; 15].join("/");
    for bad in [
        "",
        "15",
        &rows("14"),
        &rows("16"),
        &rows("7X7"),
        &rows("99999999999999999999"),
    ] {
        assert!(bad.parse::<Layout>().is_err(), "{bad}");
    }
    assert_eq!(
        rows("7B..5").parse::<Layout>().unwrap().to_string(),
        rows("7B7")
    );
    assert_round_trip::<Rules>(Command::Setup {
        layout: Layout(board("a1 o15", "h8")),
        rule: Rule::Renju,
        turn: Side::White,
    });
}

/// 仕様: 10 章(対戦相手)
#[test]
fn 対戦相手は置ける交点だけを返し_間違えない段は五を作り_五を止める() {
    let choose = |npc: &Npc<Style>, seed, state: &Gomoku| match ask(
        &mut { *npc },
        &mut Rng::new(seed),
        state,
        &state.turn,
    ) {
        Some(Command::Place { at }) => at,
        other => panic!("{}: {other:?}", npc.name),
    };
    for rule in Rule::ALL {
        // 黒の四は h8 だけで五になる
        let b = board("d8 e8 f8 g8 h3", "c8 d3 k10 l12");
        for side in [Side::Black, Side::White] {
            let d = driver(b.clone(), *rule, side);
            let legal = d.state().legal_moves();
            for npc in ROSTER {
                for seed in 0..10 {
                    let at = choose(npc, seed, d.state());
                    assert!(legal.contains(&at), "{}: {at}", npc.name);
                    if ["expert", "builder", "blocker"].contains(&npc.name) {
                        assert_eq!(at, pt("h8"), "{} の {side}", npc.name);
                    }
                }
            }
        }
    }
}

/// 仕様: 10 章(先読み)
#[test]
fn 先読みの深い相手は_両端の空いた四を作って勝つ() {
    let b = board("f8 g8 h8", "a1 c3");
    let d = driver(b, Rule::Renju, Side::Black);
    for at in chosen(d.state()) {
        assert!(list("e8 i8").contains(&at), "{at}");
    }
}

/// `expert` がシードごとに選ぶ手。
fn chosen(s: &Gomoku) -> Vec<Point> {
    (0..10)
        .filter_map(|seed| {
            let mut bot = *ROSTER.iter().find(|n| n.name == "expert")?;
            match ask(&mut bot, &mut Rng::new(seed), s, &s.turn)? {
                Command::Place { at } => Some(at),
                _ => None,
            }
        })
        .collect()
}
