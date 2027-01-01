//! 差分(`Diff`)と直列化(`Wire`)の検証。
//! ランダムな操作列で、差分だけを受け取る写し(`Replica`)が正本と毎ティック一致すること、
//! 状態・差分が1行の文字列を経由しても元に戻ることを確かめる。

mod common;

use common::{random, Match, Strategy};
use game_rts_skirmish::skirmish::rules::{Command, Rules};
use game_rts_skirmish::skirmish::{Battlefield, BattlefieldDelta, Kind, Team};
use omochabox::{Diff, RuleSet, Wire};
use omochabox_runtime::delta::{Replica, Tracked};
use omochabox_runtime::testing::{Policy, Rng};
use omochabox_runtime::{Runtime, ValueRuntime};

type Rt = Tracked<Rules, ValueRuntime<Rules>>;

#[test]
fn 差分だけ受け取る写しが毎ティック正本と一致する() {
    for seed in 0..20 {
        let mut rng = Rng::new(seed);
        let mut rt: Rt = Tracked::new(ValueRuntime::default());
        let mut replica = Replica::new(Battlefield::default(), 0);
        for _ in 0..300 {
            for _ in 0..rng.below(3) {
                let command = random(&mut rng, rt.state());
                rt.command(command);
            }
            rt.step();
            let deltas = rt.drain_deltas();
            replica.apply_frame(rt.tick(), &deltas);
            assert_eq!(
                replica.state(),
                rt.state(),
                "seed {seed} tick {}",
                rt.tick()
            );
            assert_eq!(replica.tick(), rt.tick());
        }
    }
}

#[test]
fn 状態も差分も1行の文字列を経由して元に戻る() {
    let mut rng = Rng::new(7);
    let mut players = Match::new(Strategy::Mixed, Strategy::Counter);
    let mut rt: Rt = Tracked::new(ValueRuntime::default());
    let mut replica = Replica::new(Battlefield::default(), 0);
    for _ in 0..4000 {
        while let Some(command) = players.choose(&mut rng, rt.state()) {
            rt.command(command);
        }
        rt.step();
        // 差分を文字列で送って、受け取り側で読み戻して当てる
        for delta in rt.drain_deltas() {
            let line = delta.to_line();
            let received = BattlefieldDelta::from_line(&line).expect("差分を読み戻せる");
            assert_eq!(received, delta);
            replica.apply(&received);
        }
        let line = rt.state().to_line();
        assert_eq!(
            &Battlefield::from_line(&line).expect("状態を読み戻せる"),
            rt.state()
        );
        assert_eq!(replica.state(), rt.state());
    }
}

#[test]
fn 変化がなければ差分は空() {
    let state = Battlefield::default();
    assert!(Battlefield::diff(&state, &state).is_none());
}

#[test]
fn 壊れた入力は読み込みで弾く() {
    // 始まりの状態: ティック・拠点2つ(体力 お金 列 進み具合)・次の id・ユニット・決着
    let start = "0 400 150 0 0 400 150 0 0 0 0 none";
    assert_eq!(
        Battlefield::from_line(start).unwrap(),
        Battlefield::default()
    );
    let unit = "1 red infantry 10 20 60 idle 0 none";
    // 不変条件(id の昇順・次の id 以下)を満たさない
    assert!(Battlefield::from_line(&format!("0 400 150 0 0 400 150 0 0 0 1 {unit} none")).is_err());
    assert!(
        Battlefield::from_line(&format!("0 400 150 0 0 400 150 0 0 1 2 {unit} {unit} none"))
            .is_err()
    );
    // 知らない語
    assert!(Battlefield::from_line(
        "0 400 150 0 0 400 150 0 0 1 1 1 green infantry 10 20 60 idle 0 none none"
    )
    .is_err());
    // 語が足りない・余る
    assert!(Battlefield::from_line("1 1").is_err());
    assert!(Battlefield::from_line(&format!("{start} extra")).is_err());
    // 引用符の誤り
    assert!(Battlefield::from_line("\"0").is_err());
}

/// 差分追跡の費用の目安。`ValueRuntime` だけ / 差分を取る `Tracked` / 毎回全体を複製する素朴な方法を比べる。
/// `cargo test --release -p game-rts-skirmish --test delta_wire -- --ignored --nocapture`
#[test]
#[ignore]
#[allow(clippy::disallowed_methods)]
fn 差分追跡の費用の目安() {
    // 両陣営 40 体(上限)を向かい合わせに置き、中央へ進撃させる
    fn setup() -> Battlefield {
        let mut state = Battlefield::default();
        for i in 0..40 {
            let kind = Kind::ALL[i as usize % 3];
            let (x, y) = (200 + (i / 10) * 20, 140 + (i % 10) * 40);
            for (team, x) in [(Team::Red, x), (Team::Blue, 960 - x)] {
                state = Rules::handle(state, Command::Spawn { team, kind, x, y }).state;
            }
        }
        let ids: Vec<_> = state.units().iter().map(|u| (u.id, u.team)).collect();
        for (unit, team) in ids {
            state = Rules::handle(
                state,
                Command::Attack {
                    team,
                    unit,
                    x: 480,
                    y: 320,
                },
            )
            .state;
        }
        state
    }
    use omochabox::Arg;
    let ticks = 3000;
    let start = std::time::Instant::now();
    let mut state = setup();
    for _ in 0..ticks {
        state = Rules::step(state).state;
    }
    let plain = start.elapsed();

    let start = std::time::Instant::now();
    let mut rt: Rt = Tracked::new(ValueRuntime::from_state(setup()));
    let mut delta_units = 0usize;
    for _ in 0..ticks {
        rt.step();
        delta_units += rt
            .drain_deltas()
            .iter()
            .map(|d| d.changed.len())
            .sum::<usize>();
    }
    let tracked = start.elapsed();

    let start = std::time::Instant::now();
    let mut rt = ValueRuntime::<Rules>::from_state(setup());
    let mut copied = 0usize;
    for _ in 0..ticks {
        rt.step();
        copied += rt.state().clone().units().len();
    }
    let cloned = start.elapsed();
    println!(
        "40対40 × {ticks}ティック: 素の実行 {plain:?} / 差分追跡 {tracked:?}(変化ユニット延べ{delta_units}) / 毎回全体を複製 {cloned:?}(延べ{copied}体)"
    );
}
