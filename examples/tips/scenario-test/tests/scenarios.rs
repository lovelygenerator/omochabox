//! シナリオのスナップショットテスト。`scenarios/*.scn` を実行したログが `*.expected.txt` と一致することを確かめる。
//! 意図してルールを変えたときだけ `BLESS=1 cargo test -p tip-scenario-test --test scenarios` で更新し、
//! 差分(ログの変化)を目で確認してからコミットする。

use omochabox_runtime::testing::assert_snapshots;
use omochabox_runtime::Format;
use vending::ENTRIES;

#[test]
fn すべてのシナリオのログが期待どおり() {
    assert_snapshots(
        concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios"),
        |path, source| {
            ENTRIES[0]
                .run(source)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        },
    );
}

/// 台本の書式エラーは、行番号つきで返る(台本を直す手がかりになる)。
#[test]
fn 台本の書式エラーは行番号つきで返る() {
    let err = ENTRIES[0]
        .render("refill 1\nfly\n", Format::Text)
        .unwrap_err();
    assert_eq!(err.line, 2);
}
