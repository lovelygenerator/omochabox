//! 不変条件(SPEC 11 章)を、固定シードのランダムな操作列で確かめる。

mod common;

use game_boardgame_chess::chess::rules::Rules;
use game_boardgame_chess::chess::Event;
use omochabox_runtime::testing::{parallel, Coverage, Fuzz};

#[test]
fn ランダムな操作列で不変条件が保たれ全コマンドと全部の決着が出る() {
    let runs = parallel(1..=100, 0, |seeds| {
        Fuzz::<Rules>::new()
            .seeds(seeds)
            .steps(400)
            .no_steps()
            .command(common::random)
            .check_op(common::invariants)
            .stop_on_finished()
            .run()
    });
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Finished { reason, .. } => Some(reason.to_string()),
        _ => None,
    });
    cover.add_runs(&runs);
    cover.assert_all_commands();
    cover.assert_events(&[
        "Moved",
        "Captured",
        "Castled",
        "Promoted",
        "Checked",
        "DrawOffered",
        "DrawDeclined",
        "Finished",
        "Ignored",
    ]);
    cover.assert_results(&["white_win", "black_win", "draw"]);
}
