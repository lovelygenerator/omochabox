use omochabox::RuleSet;
use omochabox_runtime::delta::{Replica, Tracked};
use omochabox_runtime::testing::Rng;
use omochabox_runtime::{Runtime, ValueRuntime};
use swarm::rules::{Command, Rules};
use swarm::{gather_brute, nearest_brute, Dot, Grid, Swarm};

fn random_swarm(rng: &mut Rng, n: usize, size: i64) -> Swarm {
    let mut state = Swarm::default();
    for _ in 0..n {
        let (x, y) = (rng.range(-size, size) as i32, rng.range(-size, size) as i32);
        state = Rules::handle(state, Command::Spawn { x, y }).state;
    }
    state
}

#[test]
fn 格子の探索は全員を調べる探索と同じ点を返す() {
    for seed in 0..40 {
        let mut rng = Rng::new(seed);
        // 狭い範囲(混み合う)から広い範囲(まばら)まで。負の座標も含む
        for size in [15, 40, 200] {
            let state = random_swarm(&mut rng, 60, size);
            let grid = Grid::build(state.dots());
            for d in state.dots() {
                assert_eq!(
                    grid.nearest(d),
                    nearest_brute(state.dots(), d),
                    "seed {seed} size {size} {d:?}"
                );
            }
        }
    }
}

#[test]
fn 格子を使うルールは全員を調べる版と同じ結果になる() {
    for seed in 0..20 {
        let mut rng = Rng::new(seed);
        let mut fast = random_swarm(&mut rng, 80, 30);
        let mut slow = fast.clone();
        for tick in 0..30 {
            let a = swarm::rules::gather(fast);
            let b = gather_brute(slow);
            assert_eq!(a, b, "seed {seed} tick {tick}");
            fast = a.state;
            slow = b.state;
        }
    }
}

#[test]
fn 見える距離の外の点は探さない() {
    let mut state = Swarm::default();
    state = Rules::handle(state, Command::Spawn { x: 0, y: 0 }).state;
    state = Rules::handle(state, Command::Spawn { x: 11, y: 0 }).state; // SIGHT(10)の外
    let grid = Grid::build(state.dots());
    assert_eq!(grid.nearest(&state.dots()[0]), None);
    state = Rules::handle(state, Command::Spawn { x: 10, y: 0 }).state; // ちょうど SIGHT
    let grid = Grid::build(state.dots());
    assert_eq!(
        grid.nearest(&state.dots()[0]),
        Some(Dot { id: 3, x: 10, y: 0 })
    );
}

type Rt = Tracked<Rules, ValueRuntime<Rules>>;

#[test]
fn 差分だけ受け取る写しが毎ティック正本と一致する() {
    for seed in 0..10 {
        let mut rng = Rng::new(seed);
        let mut rt: Rt = Tracked::new(ValueRuntime::default());
        let mut replica = Replica::new(Swarm::default(), 0);
        for _ in 0..60 {
            for _ in 0..rng.below(3) {
                rt.command(Command::Spawn {
                    x: rng.range(0, 40) as i32,
                    y: rng.range(0, 40) as i32,
                });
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
        }
    }
}

#[test]
fn 差分は変わった点だけを運ぶ() {
    let mut rt: Rt = Tracked::new(ValueRuntime::default());
    // 互いに見えないほど離れた点を100個。どれも動かない
    for i in 0..100 {
        rt.command(Command::Spawn { x: i * 50, y: 0 });
    }
    rt.drain_deltas();
    rt.step();
    assert!(rt.drain_deltas().is_empty(), "動かないなら差分は無い");

    // 1個足すと、差分は新しい1個だけ(状態は101個)
    rt.command(Command::Spawn { x: 7, y: 7 });
    let deltas = rt.drain_deltas();
    assert_eq!(deltas.len(), 1);
    assert_eq!(deltas[0].len(), 1);
    assert_eq!(rt.state().dots().len(), 101);
}

/// 規模の目安を測る(通常は走らせない): `cargo test --release -p tip-grid-delta -- --ignored --nocapture`
#[test]
#[ignore]
#[allow(clippy::disallowed_methods)]
fn 点が増えたときの速さを格子と全員探索で比べる() {
    let mut rng = Rng::new(1);
    for n in [200, 1000, 4000] {
        let state = random_swarm(&mut rng, n, 400);
        let t = std::time::Instant::now();
        let _ = swarm::rules::gather(state.clone());
        let grid = t.elapsed();
        let t = std::time::Instant::now();
        let _ = gather_brute(state);
        let brute = t.elapsed();
        println!("{n}個: 格子 {grid:?} / 全員 {brute:?}");
    }
}

#[test]
fn 極端に離れた点どうしでも桁あふれせず_見えないと判断する() {
    let dot = |id, x, y| Dot { id, x, y };
    let dots = [dot(1, i32::MIN, i32::MIN), dot(2, i32::MAX, i32::MAX)];
    assert_eq!(nearest_brute(&dots, &dots[0]), None);
}
