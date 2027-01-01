//! 台本のスナップショットテスト。全体の台本は `scenarios/*.scn`(`errand`)、戦闘だけの台本は
//! `scenarios/battle/*.scn`(`battle`)。ルールを意図して変えたときは
//! `BLESS=1 cargo test -p tutorial-errand --test scenarios` で更新し、差分を目で確認してからコミットする。

use std::fs;
use std::path::Path;

use omochabox::Arg;
use omochabox_runtime::testing::{assert_snapshots, Coverage};
use tutorial_errand::battle;
use tutorial_errand::errand::rules::Rules;
use tutorial_errand::errand::{Event, Ignore};
use tutorial_errand::narration::ErrandText;
use tutorial_errand::ENTRIES;

fn dir(sub: &str) -> String {
    format!("{}/scenarios{sub}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn 全体の台本のログが期待どおり() {
    assert_snapshots(dir(""), |path, source| {
        ENTRIES[0]
            .run(source)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    });
}

#[test]
fn 戦闘だけの台本のログが期待どおり() {
    assert_snapshots(dir("/battle"), |path, source| {
        ENTRIES[1]
            .run(source)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    });
}

fn sources(sub: &str) -> Vec<String> {
    let mut paths: Vec<_> = fs::read_dir(Path::new(&dir(sub)))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "scn"))
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| fs::read_to_string(p).unwrap())
        .collect()
}

/// 完成の定義(SPEC 1.1): 台本だけで、全コマンド・全理由・クリアとゲームオーバー・ヌシの溜めと怒りが出る。
#[test]
fn 台本で全コマンドと全理由とクリアとゲームオーバーが出る() {
    let mut cover = Coverage::<Rules>::new()
        .starts::<ErrandText>()
        .labeler(|e| match e {
            Event::Ignored { reason } => Some(format!("ignored:{reason}")),
            Event::Battle(battle::Event::Charged) => Some("charged".into()),
            Event::Battle(battle::Event::Enraged) => Some("enraged".into()),
            _ => None,
        });
    for s in sources("") {
        cover.run_scenario(&s).unwrap();
    }
    cover.assert_all_commands();
    cover.assert_labels_each(Ignore::ALL, |r| format!("ignored:{r}"));
    cover.assert_labels(&["charged", "enraged"]);
    cover.assert_results(&["clear", "gameover"]);
}

/// 戦闘のルール集合は単独の台本だけで、全コマンド・全理由・3つの決着が出る(SPEC 1.1)。
#[test]
fn 戦闘だけの台本で全コマンドと全理由と決着が出る() {
    let mut cover = Coverage::<battle::rules::Rules>::new().labeler(|e| match e {
        battle::Event::Ignored { reason } => Some(format!("{reason}")),
        battle::Event::Charged => Some("charged".into()),
        battle::Event::Enraged => Some("enraged".into()),
        _ => None,
    });
    for s in sources("/battle") {
        cover.run_scenario(&s).unwrap();
    }
    cover.assert_all_commands();
    cover.assert_labels_each(battle::Ignore::ALL, |r| format!("{r}"));
    cover.assert_labels(&["charged", "enraged"]);
    cover.assert_results(&["won", "fled", "lost"]);
}
