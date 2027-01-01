//! 計測: 探索する遊び手でシード 0〜199 を流し、到達階の分布と死因の内訳を出す。
//! `cargo test --release -p game-roguelike-delve --test measure -- --ignored --nocapture`

mod common;

use common::{Careful, Explorer};
use game_roguelike_delve::delve::rules::Rules;
use omochabox_runtime::testing::{Fuzz, Tally, UNFINISHED};

#[test]
#[ignore]
fn 探索する遊び手の到達階と死因() {
    report("探索する遊び手(Explorer)", Explorer);
}

#[test]
#[ignore]
fn 慎重な遊び手の到達階と死因() {
    report("慎重な遊び手(Delver)", Careful::default());
}

fn report(name: &str, policy: impl omochabox_runtime::testing::Policy<Rules>) {
    let runs = Fuzz::<Rules>::new()
        .seeds(0..200)
        .steps(40_000)
        .policy(policy)
        .determinism(false)
        .stop_on_finished()
        .run();
    // 終わり方: クリアか死因(決着の属性 by)。決着の整数の属性(ターン数など)の分布も出る
    let ends = Tally::of_by(&runs, |run| match (run.result(), &run.status) {
        (Some("clear"), _) => "clear".to_string(),
        (Some(_), Some(st)) => st
            .attribute("by")
            .and_then(|v| v.as_text())
            .unwrap_or("?")
            .to_string(),
        _ => UNFINISHED.to_string(),
    });
    let mut floors = Tally::new();
    for run in &runs {
        floors.count(format!("{}F", run.state.floor()));
    }
    println!("== {name}");
    println!("到達階(終わった階)の分布: {floors}");
    println!("終わり方と決着の属性: {ends}");
}
