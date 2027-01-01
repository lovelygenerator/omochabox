//! 公開の台本が、本物の Godot の中でも Rust だけで流したときと同じ結果になるかを確かめる。
//! 見る人(台本の `#!as`)に見えない出来事とユニットが、GDScript に渡らないことも比べる。
//!
//! 環境変数 `GODOT` に Godot(4.6 以上)の実行ファイルを渡したときだけ動く。
//! `GODOT=/path/to/godot cargo test -p godot-skirmish -- --ignored`

#[path = "../../../tests/common/mod.rs"]
mod common;

use game_rts_skirmish::skirmish::rules::Rules;
use game_rts_skirmish::skirmish::{view, Role};
use omochabox::Visibility;
use omochabox_runtime::scenario;
use omochabox_runtime::sync::state_hash;
use omochabox_runtime::testing::{event_kind, scenario_paths};

/// `step until …` で終わる台本。ステップ数が状態で決まるので、`Host::play` は受け付けない。
const NOT_PLAYABLE: [&str; 2] = ["siege.scn", "timeout.scn"];

#[test]
#[ignore = "Godot の実行ファイルが要る(環境変数 GODOT)"]
fn 台本は_godot_の中でも_rust_だけのときと同じ結果になる() {
    let mut scenarios = scenario_paths(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../examples/game/rts/skirmish/scenarios"
    ));
    let all = scenarios.len();
    scenarios.retain(|p| !NOT_PLAYABLE.iter().any(|name| p.ends_with(name)));
    assert_eq!(scenarios.len(), all - NOT_PLAYABLE.len());

    let expected: Vec<String> = scenarios
        .iter()
        .flat_map(|path| {
            let source = std::fs::read_to_string(path).unwrap();
            let name = scenario::header(&source)
                .unwrap()
                .role
                .map(|(_, name)| name);
            let role: Option<Role> = name.as_ref().map(|name| name.parse().unwrap());
            let viewer = name.unwrap_or("referee".to_string());
            common::native::<Rules>(
                path,
                |e| Rules::event_as(e, role.as_ref()).map(|e| event_kind(&e)),
                |s| {
                    let units = view(s, role).units.len();
                    format!("{viewer} {units} {:016x}", state_hash(s))
                },
            )
        })
        .collect();
    let project = concat!(env!("CARGO_MANIFEST_DIR"), "/project");
    assert_eq!(common::godot(project, &scenarios), expected);
}
