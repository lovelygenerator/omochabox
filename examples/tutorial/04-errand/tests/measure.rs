//! 遊び手で結果の分布を数える(SPEC 1.1・U-01・U-04)。
//! `cargo test -p tutorial-errand --test measure -- --nocapture`

mod common;

use common::{fighter, Hero};
use omochabox_runtime::testing::{Fuzz, FuzzRun, Tally};
use tutorial_errand::battle;
use tutorial_errand::data::Foe;
use tutorial_errand::data::Hero as HeroStats;
use tutorial_errand::errand::rules::Rules;

fn runs(potions_for_boss: u8) -> Vec<FuzzRun<Rules>> {
    Fuzz::<Rules>::new()
        .seeds(0..100)
        .steps(5000)
        .no_steps()
        .determinism(false)
        .stop_on_finished()
        .policy(Hero { potions_for_boss })
        .run()
}

#[test]
fn 頼まれ事を進める遊び手の結果の分布() {
    for need in [2, 3] {
        let runs = runs(need);
        // ゲームオーバーは負けた相手で分ける
        let tally = Tally::of_by(&runs, |r| Tally::label_with(r, "foe"));
        println!("薬 {need} つでヌシへ: {tally}");
        if need == 2 {
            let all = Tally::of(&runs);
            assert!(all.get("clear") > 0 && all.get("gameover") > 0, "{all}");
        }
    }
}

/// 戦闘のルール集合だけで、ヌシ戦の数値を確かめる(U-04)。入れ子にしたので、村や森を通らずに回せる。
#[test]
fn ヌシ戦だけの結果の分布() {
    for (sword, potions) in [(false, 3), (true, 0), (true, 2), (true, 3)] {
        let hero = HeroStats {
            potions,
            sword,
            ..HeroStats::default()
        };
        // 戦闘の乱数をシードごとに変えて始める(計測なので台本にしない。`from_start`)
        let runs = Fuzz::<battle::rules::Rules>::from_start(|rng| {
            battle::Battle::new(hero, Foe::Boss, omochabox::Rng::new(rng.next_u64()))
        })
        .seeds(0..100)
        .steps(100)
        .no_steps()
        .determinism(false)
        .stop_on_finished()
        .policy(fighter)
        .run();
        println!("剣 {sword} 薬 {potions}: {}", Tally::of(&runs));
    }
}

/// 遊び手の1回の操作を台本にして出す。clear.scn の元にする。
/// `ERRAND_SEED=1 cargo test -p tutorial-errand --test measure 台本 -- --ignored --nocapture`
#[test]
#[ignore]
fn 遊び手の台本を書き出す() {
    use omochabox_runtime::testing::Fixed;
    use tutorial_errand::errand::rules::Command;
    let seed: u64 = std::env::var("ERRAND_SEED")
        .map(|s| s.parse().unwrap())
        .unwrap_or(1);
    let runs = Fuzz::<Rules>::new()
        .seeds([0])
        .steps(5000)
        .no_steps()
        .determinism(false)
        .stop_on_finished()
        .policy(Fixed::new([Command::Start { seed }]).then(Hero::new()))
        .run();
    print!("{}", runs[0].scenario());
    println!("# 結果: {:?}", runs[0].state.phase);
}
