//! 進行の状態を外周が使う例: 台本の期待ログ・Fuzz の決着・結果の網羅。

use candles::rules::{Command, Rules};
use candles::ENTRIES;
use omochabox::RuleSet;
use omochabox_runtime::testing::{assert_snapshots, Coverage, Fuzz, Tally};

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
fn 火をつける前は入力待ちで燃えている間は進行中() {
    let s = candles::Candles::default();
    assert!(Rules::status(&s).is_awaiting());
    let s = Rules::handle(s, Command::Light { count: 2 }).state;
    assert_eq!(Rules::status(&s), omochabox::Status::Running);
}

#[test]
fn 決着すると結果のラベルと属性が数えられる() {
    // 遊び手: 火がついていなければつけ、燃えていれば吹き消す。
    // command_chance(1, 3) で、3回に2回はコマンドを出さずに1ステップ進める(待つ)
    let runs = Fuzz::<Rules>::new()
        .seeds(0..50)
        .steps(50)
        .command_chance(1, 3)
        .stop_on_finished()
        .policy(
            |_: &mut omochabox_runtime::testing::Rng, s: &candles::Candles| match s.phase {
                candles::Phase::Ready => Command::Light { count: 3 },
                _ => Command::Blow,
            },
        )
        .run();
    let tally = Tally::of(&runs);
    println!("{tally}");
    let mut cover = Coverage::<Rules>::new();
    cover.add_runs(&runs);
    cover.assert_results(&["clear", "burned"]);
    // 決着の属性は FuzzRun::status から読める
    let clear = runs.iter().find(|r| r.result() == Some("clear")).unwrap();
    assert_eq!(
        clear.status.as_ref().unwrap().attribute("blown"),
        Some(&omochabox::AttrValue::Int(3))
    );
}
