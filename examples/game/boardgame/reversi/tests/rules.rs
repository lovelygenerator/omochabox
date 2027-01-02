//! ルールを1つずつ確かめる(ID は SPEC.md)。

use game_boardgame_reversi::bot::ROSTER;
use game_boardgame_reversi::reversi::rules::{Command, Rules};
use game_boardgame_reversi::reversi::{
    Board, End, Event, Ignore, Layout, Reason, Reversi, Side, Square,
};
use omochabox::Rng;
use omochabox_bot::ask;
use omochabox_runtime::testing::{assert_round_trip, Driver};

fn sq(s: &str) -> Square {
    s.parse().unwrap()
}

fn list(s: &str) -> Vec<Square> {
    s.split_whitespace().map(sq).collect()
}

/// 仕様: 10 章
#[test]
fn 始めの局面で黒が置けるのは4か所() {
    let d = Driver::<Rules>::new(Reversi::default());
    assert_eq!(d.state().turn, Side::Black);
    assert_eq!(d.state().legal_moves(), list("d3 c4 f5 e6"));
}

/// 仕様: R-010・K-01・5.2
#[test]
fn 八方向の石をまとめて返し_自分の石で閉じない方向は返さない() {
    // 中央の d4 から、右の1方向だけ先が空き
    let layout = "B..B..B./.W.W.W../..WWW.../BWW.WW../..WWW.../.W.W.W../B..B..B./........";
    let board = layout.parse::<Layout>().unwrap().0;
    let flips = board.flips(Side::Black, sq("d4"));
    assert_eq!(
        flips,
        list("c3 b2 d3 d2 e3 f2 c4 b4 c5 b6 d5 d6 e5 f6"),
        "e4 f4 の先は空きなので返さない"
    );
}

/// 仕様: K-01(盤の端で閉じない方向)
#[test]
fn 盤の端まで相手の石が続く方向は返さない() {
    let layout = "......../......../......../.....WWW/......../......../......../........";
    let board = layout.parse::<Layout>().unwrap().0;
    assert!(board.flips(Side::Black, sq("e4")).is_empty());
}

/// 仕様: 4 章
#[test]
fn 置けない升は理由をつけて無視する() {
    let mut d = Driver::<Rules>::new(Reversi::default());
    for (line, reason) in [
        ("place d4", Ignore::Occupied),
        ("place a1", Ignore::NothingToFlip),
    ] {
        assert_eq!(d.line(line), [Event::Ignored { reason }], "{line}");
    }
    assert_eq!(d.state().moves, 0);
}

/// 仕様: R-012
#[test]
fn 盤が埋まる前でもどちらも置けなければ終わる() {
    let mut d = Driver::<Rules>::new(Reversi::default());
    d.line("setup BB....../......../......../......../......../......../......../......WW black");
    let end = d.state().end;
    assert_eq!(
        end,
        Some(End {
            winner: None,
            reason: Reason::NoMoves
        })
    );
}

/// 仕様: R-020(石が多くても投了した側の負け)
#[test]
fn 投了した側が負ける() {
    let mut d = Driver::<Rules>::new(Reversi::default());
    d.lines(["place d3", "resign"]);
    assert_eq!(d.state().end.unwrap().winner, Some(Side::Black));
    assert_eq!(
        d.line("resign"),
        [Event::Ignored {
            reason: Ignore::GameOver
        }]
    );
}

#[test]
fn 升と並びは書いて読み戻せる() {
    for at in Board::squares() {
        assert_eq!(sq(&at.to_string()), at);
    }
    for bad in ["", "i1", "a9", "a0", "A1", "a11", "あ"] {
        assert!(bad.parse::<Square>().is_err(), "{bad}");
    }
    for bad in [
        "",
        "B/W",
        "x......./......../......../......../......../......../......../........",
    ] {
        assert!(bad.parse::<Layout>().is_err(), "{bad}");
    }
    assert_round_trip::<Rules>(game_boardgame_reversi::reversi::rules::Command::Setup {
        layout: Layout(Board::default()),
        turn: Side::White,
    });
}

/// 仕様: 10 章(対戦相手)
#[test]
fn 対戦相手は合法手だけを返し_隅を取れるなら取る() {
    let mut d = Driver::<Rules>::new(Reversi::default());
    d.line("setup .WB...../......../......../...WB.../...BW.../......../......../........ black");
    let legal = d.state().legal_moves();
    for npc in ROSTER {
        for seed in 0..20 {
            let command = ask(&mut { *npc }, &mut Rng::new(seed), d.state(), &Side::Black);
            let Some(Command::Place { at }) = command else {
                panic!("{}: {command:?}", npc.name);
            };
            assert!(legal.contains(&at), "{}: {at}", npc.name);
            if ["expert", "master"].contains(&npc.name) {
                assert_eq!(at, sq("a1"), "{}", npc.name);
            }
        }
    }
}
