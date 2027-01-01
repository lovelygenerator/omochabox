//! 台本のスナップショットテスト。ルールを意図して変えたときは
//! `BLESS=1 cargo test -p tutorial-paint --test scenarios` で更新し、差分を目で確認してからコミットする。

use std::fs;
use std::path::Path;

use omochabox::Arg;
use omochabox_runtime::testing::{assert_snapshots, Coverage};
use tutorial_paint::paint::rules::Rules;
use tutorial_paint::paint::{Event, Ignore};
use tutorial_paint::ENTRIES;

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

/// 完成の定義(SPEC 1.1): 台本だけで、全コマンド・全理由・ぶつかり・勝ちと引き分けが出る(p1 の勝ちは遊び手の計測で出る)。
#[test]
fn 台本で全コマンドと全理由とぶつかりと決着が出る() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("scenarios");
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason } => Some(format!("ignored:{reason}")),
        Event::Bumped => Some("bumped".into()),
        Event::Blocked { .. } => Some("blocked".into()),
        _ => None,
    });
    for e in fs::read_dir(&root).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "scn") {
            cover
                .run_scenario(&fs::read_to_string(&p).unwrap())
                .unwrap();
        }
    }
    cover.assert_all_commands();
    cover.assert_labels_each(Ignore::ALL, |r| format!("ignored:{r}"));
    cover.assert_labels(&["bumped", "blocked"]);
    cover.assert_results(&["p2_win", "draw"]);
}
