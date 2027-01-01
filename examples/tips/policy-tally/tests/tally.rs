//! 遊び手(`Policy`)を書いて 200 回遊ばせ、結果を `Tally` で数える。
//! `cargo test -p tip-policy-tally -- --nocapture` で分布を見る。判断(どの遊び方が良いか)は数えた人がする。

use dice::rules::{Command, Rules};
use dice::{Dice, Phase};
use omochabox_runtime::testing::{Fixed, Fuzz, FuzzRun, Policy, Rng, Tally};

/// 合計が `at` 以上になったらやめる遊び手。
struct StopAt(u32);

impl Policy<Rules> for StopAt {
    /// 次のコマンドを選ぶ。`None` を返すと1ステップ進める(行動駆動の `no_steps` では、そのシードを終える)。
    /// 乱数は渡された `rng` だけから引く(`Fuzz` の二度流しを一致させるため)。
    fn choose(&mut self, rng: &mut Rng, s: &Dice) -> Option<Command> {
        match s.phase {
            Phase::Ready => Some(Command::Start {
                seed: rng.below(1_000_000),
            }),
            Phase::Playing if s.total < self.0 => Some(Command::Roll),
            Phase::Playing => Some(Command::Stop),
            Phase::Stopped | Phase::Bust => None,
        }
    }
}

fn play(policy: impl Policy<Rules> + 'static) -> Vec<FuzzRun<Rules>> {
    Fuzz::<Rules>::new()
        .seeds(0..200)
        .steps(50)
        .no_steps() // 行動駆動: 毎手コマンドを選ぶ
        .stop_on_finished()
        .policy(policy)
        .run()
}

#[test]
fn やめる合計ごとの結果を数える() {
    for at in [12, 15, 17, 19] {
        let runs = play(StopAt(at));
        // 結果のラベル(stop / bust)で数え、決着の整数の属性(total・rolls)の最小・中央・最大・平均も出る
        let tally = Tally::of(&runs);
        println!("{at} でやめる: {tally}");
        assert_eq!(tally.total(), 200);
    }
}

#[test]
fn ラベルを属性で分けて数える() {
    // stop を合計ごとに分ける(「stop total=17」のようなラベルになる)
    let runs = play(StopAt(17));
    let tally = Tally::of_by(&runs, |r| Tally::label_with(r, "total"));
    println!("{tally}");
    assert!(tally.get("bust") > 0);
}

#[test]
fn 決まった手順の後を遊び手に任せる() {
    // 最初の start のシードを固定し、その後を遊び手に任せる。操作列は台本にできる
    let runs = Fuzz::<Rules>::new()
        .seeds([0])
        .steps(50)
        .no_steps()
        .stop_on_finished()
        .policy(Fixed::new([Command::Start { seed: 42 }]).then(StopAt(17)))
        .run();
    let script = runs[0].scenario();
    println!("{script}");
    assert!(script.starts_with("start 42"));
}
