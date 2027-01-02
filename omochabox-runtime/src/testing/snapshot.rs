//! Snapshot tests of scripts ([`assert_snapshots`]).

use omochabox::{__tr as tr, Lang};

/// The scripts (`*.scn`) in a directory, in order of name. Empty if the directory does not exist.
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

/// A snapshot test of scripts: for each script (`*.scn`) in the directory it makes the log `render(path, script)` and
/// compares it with the `*.expected.txt` of the same name. If the environment variable `BLESS` is set, it writes the
/// expected logs instead of comparing (read the output before you use it). It fails if the directory does not exist, and
/// passes without doing anything if there are no scripts in it yet, so the test can be in place before you write any.
///
/// Who sees the log, its format and what to leave out are written at the top of each script with `#!as` / `#!format` /
/// `#!quiet`, and `Entry::run` follows them. There is no need to decide the viewer from the path.
///
/// ```ignore
/// #[test]
/// fn the_log_of_every_scenario_is_as_expected() {
///     let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");
///     assert_snapshots(dir, |path, source| {
///         ENTRIES[0].run(source)
///             .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
///     });
/// }
/// ```
///
/// The frame of the log is always in English here, whatever `OMOCHABOX_LANG` says ([`omochabox::Lang`]), so that the same
/// expected logs work on every machine.
///
/// Line endings in the expected log may be CRLF (for example, after cloning on Windows with `core.autocrlf`); they are
/// compared as LF.
///
/// # Panics
///
/// If the directory does not exist, a file cannot be read or written, an expected log is missing (without `BLESS`), or a log
/// differs from the expected one.
pub fn assert_snapshots(
    dir: impl AsRef<std::path::Path>,
    mut render: impl FnMut(&std::path::Path, &str) -> String,
) {
    let bless = std::env::var_os("BLESS").is_some();
    // ディレクトリがない(パスの誤り)なら失敗。あって台本がまだないなら、何も比べずに通す
    assert!(
        dir.as_ref().is_dir(),
        "{}",
        tr!(
            "{} does not exist (check the path of the script directory)",
            "{} がありません(台本のディレクトリのパスを確かめてください)",
            dir.as_ref().display()
        )
    );
    let paths = scenario_paths(dir.as_ref());
    if paths.is_empty() {
        eprintln!(
            "{}",
            tr!(
                "{} has no scripts (*.scn) yet; passing because there is nothing to compare",
                "{} に台本(*.scn)がまだありません。比べるものがないので通します",
                dir.as_ref().display()
            )
        );
    }
    for path in paths {
        let source = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "{}",
                tr!(
                    "cannot read {}: {e}",
                    "{} を読めません: {e}",
                    path.display()
                )
            )
        });
        // 期待ログが環境変数で変わらないように、枠は英語に決める
        let actual = Lang::En.scope(|| render(&path, &source));
        let expected_path = path.with_extension("expected.txt");
        if bless {
            std::fs::write(&expected_path, &actual).unwrap_or_else(|e| {
                panic!(
                    "{}",
                    tr!(
                        "cannot write {}: {e}",
                        "{} を書けません: {e}",
                        expected_path.display()
                    )
                )
            });
            continue;
        }
        // Windows の `core.autocrlf` で CRLF になった期待ログも同じに扱う
        let expected = std::fs::read_to_string(&expected_path)
            .unwrap_or_else(|_| {
                panic!(
                    "{}",
                    tr!(
                        "{} does not exist; generate it with BLESS=1 and review it",
                        "{} がありません。BLESS=1 で生成してレビューしてください",
                        expected_path.display()
                    )
                )
            })
            .replace("\r\n", "\n");
        assert_eq!(
            actual,
            expected,
            "{}",
            tr!(
                "the log of {} has changed; if this is intended, update it with BLESS=1",
                "{} のログが変わりました。意図した変更なら BLESS=1 で更新してください",
                path.display()
            )
        );
    }
}
