//! 台本のスナップショットテスト。ルールを意図して変えたときは
//! `BLESS=1 cargo test -p game-boardgame-chess --test scenarios` で更新し、差分を目で確認してからコミットする。

use std::fs;

use game_boardgame_chess::chess::rules::Rules;
use game_boardgame_chess::chess::{Event, Ignore, Reason};
use game_boardgame_chess::ENTRIES;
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

/// 完成の定義(SPEC 1.1): 台本だけで、全コマンド・全理由・全部の出来事・決着の全理由が出る。
#[test]
fn 台本で全コマンドと無視の全理由と決着の全理由が出る() {
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason } => Some(format!("ignored:{reason}")),
        Event::Finished { reason, .. } => Some(format!("end:{reason}")),
        _ => None,
    });
    for path in scenario_paths(DIR) {
        cover
            .run_scenario(&fs::read_to_string(path).unwrap())
            .unwrap();
    }
    cover.assert_all_commands();
    cover.assert_labels_each(Ignore::ALL, |r| format!("ignored:{r}"));
    cover.assert_labels_each(Reason::ALL, |r| format!("end:{r}"));
    cover.assert_events(&[
        "Moved",
        "Captured",
        "Castled",
        "Promoted",
        "Checked",
        "DrawOffered",
        "DrawDeclined",
        "Finished",
        "SetUp",
        "Ignored",
    ]);
}
