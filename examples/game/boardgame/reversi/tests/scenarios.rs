//! 台本のスナップショットテスト。ルールを意図して変えたときは
//! `BLESS=1 cargo test -p game-boardgame-reversi --test scenarios` で更新し、差分を目で確認してからコミットする。

use std::fs;

use game_boardgame_reversi::reversi::rules::Rules;
use game_boardgame_reversi::reversi::{Event, Ignore};
use game_boardgame_reversi::ENTRIES;
use omochabox::Arg;
use omochabox_runtime::testing::{assert_snapshots, scenario_paths, Coverage};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");

#[test]
fn すべての台本のログが期待どおり() {
    assert_snapshots(DIR, |path, source| {
        ENTRIES[0]
            .run(source)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    });
}

/// 完成の定義(SPEC 1.1): 台本だけで、全コマンド・全理由・全部の出来事・全部の決着が出る。
#[test]
fn 台本で全コマンドと全理由と全部の決着が出る() {
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason } => Some(reason.to_string()),
        _ => None,
    });
    for path in scenario_paths(DIR) {
        cover
            .run_scenario(&fs::read_to_string(path).unwrap())
            .unwrap();
    }
    cover.assert_all_commands();
    cover.assert_labels_each(Ignore::ALL, |r| r.to_string());
    cover.assert_events(&[
        "Placed", "Flipped", "Passed", "Finished", "SetUp", "Ignored",
    ]);
    cover.assert_results(&["black_win", "white_win", "draw"]);
}
