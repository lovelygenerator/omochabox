//! 実際に指された棋譜を、始めから詰みまで流す。

mod common;

use game_boardgame_chess::chess::rules::{Command, Rules};
use game_boardgame_chess::chess::{Chess, Reason, Side};
use omochabox_runtime::testing::Driver;

#[test]
fn 有名な2局が最後の手で白の勝ちになる() {
    for text in [common::OPERA, common::IMMORTAL] {
        let mut d = Driver::<Rules>::new(Chess::default()).check(common::invariants);
        for mv in common::read_game(text) {
            assert!(d.state().end.is_none());
            d.command(Command::Move { mv });
        }
        let end = d.state().end.expect("詰んで終わる");
        assert_eq!(
            (end.winner, end.reason),
            (Some(Side::White), Reason::Checkmate)
        );
    }
}

/// `scenarios/opera.scn` の元。
#[test]
#[ignore = "台本の書き出し"]
fn 棋譜を台本に書き出す() {
    for mv in common::read_game(common::OPERA) {
        println!("move {mv}");
    }
}
