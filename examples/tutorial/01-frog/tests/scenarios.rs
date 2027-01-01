//! 台本のスナップショットテスト。
//! `scenarios/*.scn` を実行したログが、`*.expected.txt` と一致することを確認する。
//! ルールを意図して変えたときは `BLESS=1 cargo test -p tutorial-frog --test scenarios` で更新し、
//! 差分(ログの変化)を目で確認してからコミットする。

use std::fs;
use std::path::Path;

use omochabox::Arg;
use omochabox_runtime::testing::{assert_snapshots, Coverage};
use tutorial_frog::frog::rules::Rules;
use tutorial_frog::frog::{Cause, Event, Ignore};
use tutorial_frog::ENTRIES;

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

/// 完成の定義(SPEC 1.1): 台本だけで、全コマンド・全理由の無視・全死因・クリアとゲームオーバーが出る。
#[test]
fn 台本で全コマンドと全理由と全死因とクリアとゲームオーバーが出る() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("scenarios");
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason } => Some(format!("ignored:{reason}")),
        Event::Died { cause, .. } => Some(format!("died:{cause}")),
        Event::NestFilled { bonus: 100, .. } => Some("dragonfly".into()),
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
    cover.assert_labels_each(Cause::ALL, |c| format!("died:{c}"));
    cover.assert_labels(&["dragonfly"]);
    cover.assert_results(&["clear", "gameover"]);
}
