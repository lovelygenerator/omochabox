//! 開始局面のテスト: 期待ログ(#!from の台本を含む)と、開始局面からの網羅。

use omochabox_runtime::testing::{assert_snapshots, Coverage};
use std::fs;
use sugoroku::narration::SugorokuText;
use sugoroku::rules::Rules;
use sugoroku::{Board, ENTRIES};

#[test]
fn すべての台本のログが期待どおり() {
    assert_snapshots(
        concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios"),
        |path, source| {
            ENTRIES[0]
                .run(source)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        },
    );
}

#[test]
fn 同じ名前からは毎回同じ局面になる() {
    assert_eq!(Board::near_goal(), Board::near_goal());
}

#[test]
fn 開始局面から始める台本も網羅に数えられる() {
    // Coverage::starts で開始局面を登録すると、#!from の台本も run_scenario で流せる
    let mut cover = Coverage::<Rules>::new().starts::<SugorokuText>();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|x| x == "scn") {
            cover
                .run_scenario(&fs::read_to_string(&path).unwrap())
                .unwrap();
        }
    }
    cover.assert_all_commands();
}
