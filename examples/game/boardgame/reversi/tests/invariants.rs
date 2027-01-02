//! 不変条件(SPEC 11 章 I-01〜I-06)を、固定シードのランダムな操作列で確かめる。

mod common;

use game_boardgame_reversi::reversi::rules::Rules;
use game_boardgame_reversi::reversi::{Event, Ignore};
use omochabox::Arg;
use omochabox_runtime::testing::{Coverage, Fuzz};

#[test]
fn ランダムな操作列で不変条件が保たれ全部の出来事と決着が出る() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=200)
        .steps(70)
        .no_steps()
        .command(common::random)
        .check_op(common::invariants)
        .run();
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason } => Some(reason.to_string()),
        _ => None,
    });
    cover.add_runs(&runs);
    cover.assert_all_commands();
    cover.assert_events(&["Placed", "Flipped", "Passed", "Finished", "Ignored"]);
    cover.assert_labels_each(Ignore::ALL, |r| r.to_string());
    cover.assert_results(&["black_win", "white_win", "draw"]);
}
