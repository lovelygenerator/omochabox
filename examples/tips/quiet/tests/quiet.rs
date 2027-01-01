//! 細かい出来事を省いた期待ログと、省かずに数える網羅。

use cuckoo::rules::Rules;
use cuckoo::{Event, ENTRIES};
use omochabox_runtime::testing::{assert_snapshots, Coverage};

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
fn quiet_の台本のログは鳴いた行だけになる() {
    let log = ENTRIES[0].run("#!quiet\nstep 24\n").unwrap();
    assert!(!log.contains("カチ"));
    assert_eq!(log.matches("ポッポー").count(), 2);
}

#[test]
fn 網羅は省かずに数える() {
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ticked { .. } => Some("ticked".into()),
        Event::Cuckoo { .. } => Some("cuckoo".into()),
    });
    cover.run_scenario("#!quiet\nstep 12\n").unwrap();
    cover.assert_labels(&["ticked", "cuckoo"]);
}
