//! 網羅(SPEC 1.1): 全コマンド・`Ignored` の全理由・決着の全種類・主な出来事が、
//! ランダムな操作・遊び手の対戦・台本のどれかで1回以上出る。

mod common;

use common::{random, Match, Strategy};
use game_rts_skirmish::skirmish::rules::Rules;
use game_rts_skirmish::skirmish::{Event, Ignore};
use omochabox::Arg;
use omochabox_runtime::testing::{Coverage, Fuzz};
use std::fs;

#[test]
fn 全コマンド_全理由_全決着が出る() {
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason, .. } => Some(format!("ignored:{reason}")),
        Event::Spotted { .. } => Some("spotted".into()),
        Event::Arrived { .. } => Some("arrived".into()),
        Event::Trained { .. } => Some("trained".into()),
        Event::BaseHit { .. } => Some("base_hit".into()),
        Event::Died { .. } => Some("died".into()),
        _ => None,
    });
    cover.add_runs(
        &Fuzz::<Rules>::new()
            .seeds(1..=5)
            .steps(1500)
            .command(random)
            .run(),
    );
    // blue_win は遊び手の対戦で出す(mixed は counter に負ける)
    cover.add_runs(
        &Fuzz::<Rules>::new()
            .seeds(1..=2)
            .steps(20_000)
            .policy(Match::new(Strategy::Mixed, Strategy::Counter))
            .stop_on_finished()
            .run(),
    );
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|x| x == "scn") {
            cover
                .run_scenario(&fs::read_to_string(&path).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }
    cover.assert_all_commands();
    cover.assert_labels_each(Ignore::ALL.iter(), |r| format!("ignored:{r}"));
    cover.assert_labels(&["spotted", "arrived", "trained", "base_hit", "died"]);
    cover.assert_results(&["red_win", "blue_win", "draw"]);
}
