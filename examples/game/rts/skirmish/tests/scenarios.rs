//! シナリオのスナップショットテスト。
//! `scenarios/*.scn` を実行したログが、`*.expected.txt` と一致することを確認する。
//! ルールを意図して変えたときは `BLESS=1 cargo test -p game-rts-skirmish --test scenarios` で更新し、
//! 差分(ログの変化)を目で確認してからコミットする。

use game_rts_skirmish::ENTRIES;
use omochabox_runtime::testing::assert_snapshots;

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
