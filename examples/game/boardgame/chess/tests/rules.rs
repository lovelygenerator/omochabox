//! ルールを1つずつ確かめる(ID は SPEC.md)。

use game_boardgame_chess::bot::{Style, ROSTER};
use game_boardgame_chess::chess::rules::{Command, Rules};
use game_boardgame_chess::chess::{san, Chess, Event, Fen, Ignore, Move, Reason, Side};
use omochabox::Rng;
use omochabox_bot::{ask, Npc};
use omochabox_runtime::testing::{assert_round_trip, Driver};

fn from(fen: &str) -> Driver<'static, Rules> {
    Driver::new(fen.parse::<Fen>().unwrap().into())
}

fn reason(d: &Driver<'_, Rules>) -> Option<(Option<Side>, Reason)> {
    d.state().end.map(|e| (e.winner, e.reason))
}

fn ignored(d: &mut Driver<'_, Rules>, line: &str) -> Option<Ignore> {
    match d.line(line) {
        [Event::Ignored { reason }] => Some(*reason),
        _ => None,
    }
}

/// 仕様: K-03
#[test]
fn キャスリングできない理由を区別する() {
    for (fen, mv, why) in [
        (
            "4k3/8/8/8/8/8/8/R3K2R w - - 0 1",
            "e1g1",
            Ignore::CastlingLost,
        ),
        (
            "4k3/8/8/8/8/8/8/RN2K2R w KQ - 0 1",
            "e1c1",
            Ignore::CastlingBlocked,
        ),
        (
            "4kr2/8/8/8/8/8/8/R3K2R w KQ - 0 1",
            "e1g1",
            Ignore::CastlingAttacked,
        ),
        (
            "4k3/4r3/8/8/8/8/8/R3K2R w KQ - 0 1",
            "e1g1",
            Ignore::CastlingAttacked,
        ),
    ] {
        assert_eq!(
            ignored(&mut from(fen), &format!("move {mv}")),
            Some(why),
            "{fen}"
        );
    }
}

/// 仕様: K-03(ルークだけが通る b1 の利きは関係しない)
#[test]
fn クイーン側はb列に利きがあってもキャスリングできる() {
    let mut d = from("1r2k3/8/8/8/8/8/8/R3K3 w Q - 0 1");
    d.line("move e1c1");
    assert_eq!(
        d.state().fen().to_string(),
        "1r2k3/8/8/8/8/8/8/2KR4 b - - 1 1"
    );
}

/// 仕様: K-03
#[test]
fn ルークが取られると相手の権利もなくなる() {
    let mut d = from("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
    d.line("move a1a8");
    assert_eq!(
        d.state().fen().to_string(),
        "R3k2r/8/8/8/8/8/8/4K2R b Kk - 0 1"
    );
}

/// 仕様: K-02・FIDE 9.2.3
#[test]
fn アンパッサンの升は実際に取れるときだけ残る() {
    let after = |fen: &str, mv: &str| {
        let mut d = from(fen);
        d.line(&format!("move {mv}"));
        d.state().position.en_passant.map(|q| q.to_string())
    };
    // 隣にポーンがいない
    assert_eq!(after("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1", "e2e4"), None);
    // 隣にいる
    assert_eq!(
        after("4k3/8/8/8/3p4/8/4P3/4K3 w - - 0 1", "e2e4"),
        Some("e3".into())
    );
    // 隣にいるが、取ると2つのポーンが段から消えて自分の王が取られる
    assert_eq!(after("8/8/8/8/k2p3R/8/4P3/4K3 w - - 0 1", "e2e4"), None);
}

/// 仕様: R-020(75 手目の手が詰みなら、詰みが先。FIDE 9.6.2)
#[test]
fn 詰みは75手の引き分けより先() {
    let mut d = from("6k1/5ppp/8/8/8/8/8/R3K3 w - - 149 200");
    d.line("move a1a8");
    assert_eq!(reason(&d), Some((Some(Side::White), Reason::Checkmate)));
    let mut d = from("6k1/5ppp/8/8/8/8/8/R3K3 w - - 149 200");
    d.line("move a1a7");
    assert_eq!(reason(&d), Some((None, Reason::SeventyFiveMoves)));
}

/// 仕様: K-04
#[test]
fn 駒の種類だけで詰ませられない局面を見分ける() {
    for (fen, dead) in [
        ("4k3/8/8/8/8/8/8/4K3 w - - 0 1", true),
        ("4k3/8/8/8/8/8/8/4KN2 w - - 0 1", true),
        ("4k3/8/8/8/8/8/8/4KB2 w - - 0 1", true),
        // 同じ色の升のビショップだけ / 違う色の升
        ("2b1k3/8/8/8/8/8/8/4KB2 w - - 0 1", true),
        ("4kb2/8/8/8/8/8/8/4KB2 w - - 0 1", false),
        ("4kn2/8/8/8/8/8/8/4KN2 w - - 0 1", false),
        ("4k3/8/8/8/8/8/8/3NKN2 w - - 0 1", false),
        ("4k3/8/8/8/8/8/P7/4K3 w - - 0 1", false),
        ("4k3/8/8/8/8/8/8/4K2R w - - 0 1", false),
    ] {
        assert_eq!(
            fen.parse::<Fen>().unwrap().position.is_dead(),
            dead,
            "{fen}"
        );
    }
}

/// 仕様: R-032
#[test]
fn 請求できるのは3回目の同じ局面か50手ずつの後だけ() {
    let mut d = Driver::<Rules>::new(Chess::default());
    let round = ["move g1f3", "move g8f6", "move f3g1", "move f6g8"];
    d.lines(round);
    assert_eq!(ignored(&mut d, "claim_draw"), Some(Ignore::NothingToClaim));
    d.lines(round);
    d.line("claim_draw");
    assert_eq!(reason(&d), Some((None, Reason::Threefold)));

    let mut d = from("4k3/8/8/8/8/8/8/R3K3 w - - 99 80");
    assert_eq!(ignored(&mut d, "claim_draw"), Some(Ignore::NothingToClaim));
    d.lines(["move a1a2", "claim_draw"]);
    assert_eq!(reason(&d), Some((None, Reason::FiftyMoves)));
}

/// 仕様: FIDE 9.2.3(駒の並びが同じでも、キャスリングの権利が違えば別の局面)
#[test]
fn 権利が違う局面は同じ局面と数えない() {
    let mut d = from("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
    d.lines(["move h1g1", "move h8g8", "move g1h1", "move g8h8"]);
    assert_eq!(d.state().repeats(), 1);
    d.lines(["move h1g1", "move h8g8", "move g1h1", "move g8h8"]);
    assert_eq!(d.state().repeats(), 2);
}

/// 仕様: R-030・R-031
#[test]
fn 提案には相手だけが応じられ_指すと断ったことになる() {
    let mut d = Driver::<Rules>::new(Chess::default());
    d.line("offer_draw");
    assert_eq!(ignored(&mut d, "accept_draw"), Some(Ignore::NoOffer));
    assert_eq!(ignored(&mut d, "offer_draw"), Some(Ignore::OfferPending));
    d.line("move e2e4");
    assert!(matches!(
        d.line("move e7e5"),
        [
            Event::DrawDeclined { side: Side::Black },
            Event::Moved { .. }
        ]
    ));
    assert_eq!(d.state().offer, None);
}

/// 仕様: 6 章(棋譜の表記)
#[test]
fn 同じ升へ行ける駒が複数あれば最も短い区別を添える() {
    for (fen, mv, text) in [
        ("4k3/8/8/8/8/8/8/RN2KN1R w KQ - 0 1", "b1d2", "Nbd2"),
        ("4k3/8/8/R7/8/8/8/R3K3 w - - 0 1", "a1a3", "R1a3"),
        ("8/8/1k6/8/4Q2Q/8/8/K6Q w - - 0 1", "h4e1", "Qh4e1"),
        // f3 のナイトは王を守っていて動けないので、区別は要らない
        ("4k3/8/5r2/8/8/5N2/8/1N3K2 w - - 0 1", "b1d2", "Nd2"),
        ("3rk3/4P3/8/8/8/8/8/4K3 w - - 0 1", "e7d8q", "exd8=Q+"),
    ] {
        let p = fen.parse::<Fen>().unwrap().position;
        assert_eq!(san(&p, mv.parse().unwrap()), text, "{fen}");
    }
}

#[test]
fn 正しくない局面と手の表記は読めない() {
    for bad in [
        "",
        "8/8/8/8/8/8/8/8 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - - 0",
        "4k3/8/8/8/8/8/8/4K4 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 x - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w K - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - e6 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - - 151 1",
        "4k3/8/8/8/8/8/8/P3K3 w - - 0 1",
        "4k3/8/8/8/8/8/8/4RK2 w - - 0 1",
    ] {
        assert!(bad.parse::<Fen>().is_err(), "{bad}");
    }
    for bad in [
        "", "e2", "e2e9", "e7e8k", "e7e8p", "e7e8Q", "e2e4qq", "え2e4",
    ] {
        assert!(bad.parse::<Move>().is_err(), "{bad}");
    }
    assert_round_trip::<Rules>(Command::Setup {
        fen: Chess::default().fen(),
    });
}

/// 仕様: 10 章(対戦相手)
#[test]
fn 対戦相手は合法手だけを返し_強い段は1手詰めを指し_ただで取られる手を避ける() {
    let strong = ["expert", "hunter", "marcher", "counter"];
    let choose = |npc: &Npc<Style>, seed, state: &Chess| match ask(
        &mut { *npc },
        &mut Rng::new(seed),
        state,
        &Side::White,
    ) {
        Some(Command::Move { mv }) => mv,
        other => panic!("{}: {other:?}", npc.name),
    };
    let start = Chess::default();
    let legal = start.legal_moves();
    let mate = from("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1");
    // d5 のポーンは e6 のポーンに守られている
    let bait = from("4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1");
    for npc in ROSTER {
        for seed in 0..5 {
            assert!(legal.contains(&choose(npc, seed, &start)), "{}", npc.name);
            if strong.contains(&npc.name) {
                let mv = choose(npc, seed, mate.state());
                assert_eq!(mv, "a1a8".parse().unwrap(), "{}", npc.name);
                let mv = choose(npc, seed, bait.state());
                assert_ne!(mv, "d1d5".parse().unwrap(), "{}", npc.name);
            }
        }
    }
}
