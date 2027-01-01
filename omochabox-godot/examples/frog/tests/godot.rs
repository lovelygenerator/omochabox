//! 公開の台本が、本物の Godot の中でも Rust だけで流したときと同じ結果になるかを確かめる。
//!
//! 環境変数 `GODOT` に Godot(4.6 以上)の実行ファイルを渡したときだけ動く。
//! `GODOT=/path/to/godot cargo test -p godot-frog -- --ignored`

#[path = "../../../tests/common/mod.rs"]
mod common;

use omochabox_runtime::sync::state_hash;
use omochabox_runtime::testing::{event_kind, scenario_paths};
use tutorial_frog::frog::rules::Rules;

#[test]
#[ignore = "Godot の実行ファイルが要る(環境変数 GODOT)"]
fn 台本は_godot_の中でも_rust_だけのときと同じ結果になる() {
    let scenarios = scenario_paths(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../examples/tutorial/01-frog/scenarios"
    ));
    assert!(!scenarios.is_empty());
    let expected: Vec<String> = scenarios
        .iter()
        .flat_map(|path| {
            common::native::<Rules>(
                path,
                |e| Some(event_kind(e)),
                |s| format!("{} {:016x}", s.score, state_hash(s)),
            )
        })
        .collect();
    let project = concat!(env!("CARGO_MANIFEST_DIR"), "/project");
    assert_eq!(common::godot(project, &scenarios), expected);
}
