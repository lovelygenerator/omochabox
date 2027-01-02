//! 実際に指された棋譜を、始めから終わりまで流す。

mod common;

use game_boardgame_shogi::shogi::rules::{Command, Rules};
use game_boardgame_shogi::shogi::Shogi;
use omochabox_runtime::testing::Driver;

/// 棋譜の表記がどの手でも1つの合法手に決まることも、`read_game` が確かめる。
#[test]
fn 最も古い棋譜を133手目まで流せる() {
    let mut d = Driver::<Rules>::new(Shogi::default()).check(common::invariants);
    for mv in common::read_game(common::OLDEST) {
        assert!(d.state().end.is_none());
        d.command(Command::Move { mv });
    }
    assert_eq!(d.state().number, 134);
}

/// `scenarios/oldest.scn` の元。
#[test]
#[ignore = "台本の書き出し"]
fn 棋譜を台本に書き出す() {
    for mv in common::read_game(common::OLDEST) {
        println!("move {mv}");
    }
}
