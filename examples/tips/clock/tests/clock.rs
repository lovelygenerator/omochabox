//! 時刻で書いた台本の期待ログと、時刻とステップ数の違い。

use omochabox::RuleSet;
use omochabox_runtime::testing::{assert_snapshots, Driver};
use oven::rules::{Command, Rules};
use oven::{Oven, ENTRIES};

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
fn 時刻はステップ数とは別に進む() {
    let mut d = Driver::<Rules>::new(Oven::default());
    d.command(Command::Bake);
    d.steps(6);
    assert_eq!(Rules::clock(d.state()), Some(30));
    assert_eq!(d.steps_taken(), 6);
    d.command(Command::Peek); // のぞいても時刻は進まないが、焼き上がりが延びる
    d.steps(8);
    assert!(Rules::status(d.state()).result().is_some());
    assert_eq!(Rules::clock(d.state()), Some(70));
}
