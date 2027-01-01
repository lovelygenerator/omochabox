//! 台本のスナップショットテスト([`assert_snapshots`])。

/// ディレクトリの台本(`*.scn`)を名前順に返す。ディレクトリがなければ空。
pub fn scenario_paths(dir: impl AsRef<std::path::Path>) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir.as_ref()) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "scn"))
        .collect();
    paths.sort();
    paths
}

/// 台本のスナップショットテスト: ディレクトリの台本(`*.scn`)ごとに `render(パス, 台本)` のログを作り、
/// 同じ名前の `*.expected.txt` と比べる。環境変数 `BLESS` があれば、比べずに期待ログを書き出す
/// (出力を目で確かめてから使う)。ディレクトリがなければ失敗し、あって台本がまだ1つもなければ何もせずに通す
/// (台本を書く前の実装の段階でテストを置いておける)。
///
/// 台本ごとの見る人・形式・省き方は、台本の先頭の `#!as` / `#!format` / `#!quiet` に書き、
/// `Entry::run` で流す。パスで見る人を決める必要はない。
///
/// ```ignore
/// #[test]
/// fn すべてのシナリオのログが期待どおり() {
///     let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");
///     assert_snapshots(dir, |path, source| {
///         ENTRIES[0].run(source)
///             .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
///     });
/// }
/// ```
///
/// 期待ログの改行が CRLF でも(Windows の `core.autocrlf` で clone したときなど)、LF として比べる。
///
/// # Panics
///
/// ディレクトリがない・ファイルを読み書きできない・期待ログがない(`BLESS` なし)・ログが期待と違うとき。
pub fn assert_snapshots(
    dir: impl AsRef<std::path::Path>,
    mut render: impl FnMut(&std::path::Path, &str) -> String,
) {
    let bless = std::env::var_os("BLESS").is_some();
    // ディレクトリがない(パスの誤り)なら失敗。あって台本がまだないなら、何も比べずに通す
    assert!(
        dir.as_ref().is_dir(),
        "{} がありません(台本のディレクトリのパスを確かめてください)",
        dir.as_ref().display()
    );
    let paths = scenario_paths(dir.as_ref());
    if paths.is_empty() {
        eprintln!(
            "{} に台本(*.scn)がまだありません。比べるものがないので通します",
            dir.as_ref().display()
        );
    }
    for path in paths {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} を読めません: {e}", path.display()));
        let actual = render(&path, &source);
        let expected_path = path.with_extension("expected.txt");
        if bless {
            std::fs::write(&expected_path, &actual)
                .unwrap_or_else(|e| panic!("{} を書けません: {e}", expected_path.display()));
            continue;
        }
        // Windows の `core.autocrlf` で CRLF になった期待ログも同じに扱う
        let expected = std::fs::read_to_string(&expected_path)
            .unwrap_or_else(|_| {
                panic!(
                    "{} がありません。BLESS=1 で生成してレビューしてください",
                    expected_path.display()
                )
            })
            .replace("\r\n", "\n");
        assert_eq!(
            actual,
            expected,
            "{} のログが変わりました。意図した変更なら BLESS=1 で更新してください",
            path.display()
        );
    }
}
