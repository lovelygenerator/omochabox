use omochabox_runtime::testing::assert_snapshots;

#[test]
fn すべてのシナリオのログが期待どおり() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scenarios");
    for entry in {{sim}}::ENTRIES {
        // 台本と同じ名前の *.expected.txt と比べる。BLESS=1 なら書き出す。
        // 見る人・形式は台本の先頭の #!as / #!format に従う(Entry::run)
        assert_snapshots(root.join(entry.name), |path, source| {
            entry
                .run(source)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        });
    }
}
