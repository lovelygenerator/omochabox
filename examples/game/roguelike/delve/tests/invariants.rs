//! 不変条件(SPEC 11 章 I-01〜I-15)を、固定シードの2つの遊び手(ランダム・探索)の操作列で確かめる。

mod common;

use common::{random, Careful, Explorer};
use game_roguelike_delve::delve::rules::{Command, Rules};
use game_roguelike_delve::delve::{check, Dungeon, Event, Ignore};
use omochabox::{RuleSet, Status};
use omochabox_runtime::testing::{Coverage, Fuzz};
use omochabox_runtime::{Runtime, ValueRuntime};

fn invariants(before: &Dungeon, after: &Dungeon, events: &[Event]) -> Result<(), String> {
    check(before, after, events)?;
    // I-13
    match (after.finished(), Rules::status(after)) {
        (None, Status::AwaitingInput { .. }) | (Some(_), Status::Finished { .. }) => Ok(()),
        (f, s) => Err(format!("I-13: finished={f:?} なのに status={s:?}")),
    }
}

#[test]
fn ランダムな遊び手で不変条件が保たれる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=30)
        .steps(200)
        .no_steps()
        .policy(random)
        .check(invariants)
        .stop_on_finished()
        .run();
    // 仕込み以外の全コマンドが出た(`policy` は生成漏れを検査しないので数える)
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason } => Some(format!("{reason:?}")),
        _ => None,
    });
    cover.add_runs(&runs).assert_all_commands();
    for c in Rules::COMMANDS.iter().filter(|c| c.staging) {
        assert_eq!(cover.command_count(c.name), 0, "仕込み {} が出た", c.name);
    }
    cover.assert_labels(&[
        "Blocked",
        "NotOnStairs",
        "NoItem",
        "AlreadyStarted",
        "Occupied",
        "NotEquipment",
    ]);
}

/// 既定のテストでは数秒に収まるよう手数を絞る(デバッグビルドで1コマンド約1ms。多く流すのは measure.rs)。
#[test]
fn 探索する遊び手で不変条件が保たれる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=4)
        .steps(600)
        .no_steps()
        .policy(Explorer)
        .check(invariants)
        .stop_on_finished()
        .run();
    // 探索する遊び手は1階より先へ進める
    let deeper = runs.iter().filter(|r| r.state.floor() >= 2).count();
    assert!(deeper >= 2, "2階以上に着いたのは {deeper} 本");
}

/// 慎重な遊び手(`bot::Delver`)も不変条件を保ち、無効な操作をしない。
#[test]
fn 慎重な遊び手で不変条件が保たれ_無効な操作をしない() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=4)
        .steps(800)
        .no_steps()
        .policy(Careful::default())
        .check(invariants)
        .stop_on_finished()
        .run();
    for r in &runs {
        assert!(
            !r.events.iter().any(|e| matches!(e, Event::Ignored { .. })),
            "シード {}: 遊び手が無効な操作をした",
            r.seed
        );
    }
}

/// I-14: `ON_STEP` は空で、`step` は状態を変えない。
#[test]
fn ステップは状態を変えない() {
    assert!(Rules::ON_STEP.is_empty());
    let mut rt = ValueRuntime::<Rules>::default();
    rt.command(Command::Start { seed: 5 });
    let before = rt.state().clone();
    for _ in 0..5 {
        assert!(rt.step().is_empty());
    }
    assert_eq!(rt.state(), &before);
}

/// 途中でスナップショットを取り、写しから続けても同じ結果になる。
#[test]
fn スナップショットから続けても同じ結果になる() {
    for seed in [7u64, 21] {
        let mut rt = ValueRuntime::<Rules>::default();
        rt.command(Command::Start { seed });
        let mut explorer = Explorer;
        let mut rng = omochabox_runtime::testing::Rng::new(seed);
        let mut next = |state: &Dungeon| {
            omochabox_runtime::testing::Policy::<Rules>::choose(&mut explorer, &mut rng, state)
                .unwrap()
        };
        for _ in 0..80 {
            let c = next(rt.state());
            rt.command(c);
        }
        let mut copy = ValueRuntime::<Rules>::from_snapshot(rt.snapshot());
        for _ in 0..80 {
            let c = next(rt.state());
            let a = rt.command(c.clone());
            let b = copy.command(c);
            assert_eq!(a, b);
        }
        assert_eq!(rt.state(), copy.state());
    }
}

/// 開始前・終了後のコマンドは理由つきで無視される(R-002)。
#[test]
fn 開始前と終了後は無視される() {
    let out = Rules::handle(Dungeon::default(), Command::Wait);
    assert_eq!(
        out.events,
        vec![Event::Ignored {
            reason: Ignore::NotStarted
        }]
    );
    let out = Rules::handle(
        Dungeon::default(),
        Command::Give {
            kind: "heal".parse().unwrap(),
        },
    );
    assert_eq!(
        out.events,
        vec![Event::Ignored {
            reason: Ignore::NotStarted
        }]
    );
}
