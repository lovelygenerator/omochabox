//! シナリオのスナップショットテスト。
//! `scenarios/*.scn` を実行したログが、`*.expected.txt` と一致することを確認する。
//! `watch_*.scn` は観戦者(`--as spectator`)、`p<N>_*.scn` は席(`--as p<N>`)、
//! ほかは審判(役割なし)の視点で実行する(`Entry::render_as`)。`play*.scn` は `--format brief`。
//! ルールを意図して変えたときは `BLESS=1 cargo test -p game-boardgame-frontier --test scenarios` で更新し、
//! 差分(ログの変化)を目で確認してからコミットする。

use std::fs;
use std::path::{Path, PathBuf};

use game_boardgame_frontier::frontier::rules::Rules;
use game_boardgame_frontier::ENTRIES;
use omochabox_runtime::cli::find;
use omochabox_runtime::testing::assert_snapshots;
use omochabox_runtime::testing::Coverage;

/// 台本の一覧(まだ台本がなければ空)。
fn scenario_paths() -> Vec<PathBuf> {
    omochabox_runtime::testing::scenario_paths(concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios"))
}

/// 台本の先頭の指定(`#!as` / `#!format`)どおりに流す。
fn render(path: &Path) -> String {
    let entry = find(ENTRIES, "frontier").unwrap();
    let source = fs::read_to_string(path).unwrap();
    entry
        .run(&source)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn すべてのシナリオのログが期待どおり() {
    assert_snapshots(
        concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios"),
        |path, _| render(path),
    );
}

/// 完成の定義(1.1): 仕込みを除く全コマンドと `Ignored` の全理由が台本で 1 回以上出て、勝利と上限の決着も出る
/// (台本を実行して Coverage で数える)。台本がまだなければ確かめない。
#[test]
fn 台本で仕込みを除く全コマンドと全理由と決着が出る() {
    use game_boardgame_frontier::frontier::{Event, Ignore};
    let paths = scenario_paths();
    if paths.is_empty() {
        return;
    }
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason, .. } => Some(format!("{reason:?}")),
        _ => None,
    });
    for path in paths {
        let source = fs::read_to_string(&path).unwrap();
        cover
            .run_scenario(&source)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
    cover.assert_all_commands();
    cover.assert_labels_each(Ignore::ALL, |r| format!("{r:?}"));
    cover.assert_results(&["p1_win", "timeout"]);
}
