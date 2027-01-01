use door::rules::{Command, Rules};
use door::{Door, Event, Reason};
use omochabox_runtime::testing::Fuzz;
use omochabox_runtime::{Runtime, ValueRuntime};

#[test]
fn 効かない操作は状態を変えず無視のイベントを返す() {
    let mut rt = ValueRuntime::<Rules>::from_state(Door::Locked);
    assert_eq!(
        rt.command(Command::Open),
        vec![Event::Ignored {
            reason: Reason::LockedShut
        }]
    );
    assert_eq!(rt.state(), &Door::Locked);
}

#[test]
fn 開けたまま鍵はかけられない() {
    let mut rt = ValueRuntime::<Rules>::from_state(Door::Open);
    assert_eq!(
        rt.command(Command::Lock),
        vec![Event::Ignored {
            reason: Reason::StillOpen
        }]
    );
}

/// 不変条件: 状態が変わらなかった操作には、必ず `Ignored` が付く(黙って無視しない)。
/// 逆に、状態が変わった操作に `Ignored` は付かない。
fn check(before: &Door, after: &Door, events: &[Event]) -> Result<(), String> {
    let ignored = events.iter().any(|e| matches!(e, Event::Ignored { .. }));
    match (before == after, ignored) {
        (true, false) => Err("状態が変わらないのに Ignored が無い(黙って無視している)".into()),
        (false, true) => Err("状態が変わったのに Ignored が付いている".into()),
        _ => Ok(()),
    }
}

#[test]
fn ランダムな操作列でも黙って無視される操作はない() {
    Fuzz::<Rules>::new()
        .seeds(1..=100)
        .steps(60)
        .command(|rng, _| match rng.below(4) {
            0 => Command::Open,
            1 => Command::Close,
            2 => Command::Lock,
            _ => Command::Unlock,
        })
        .check(check)
        .run();
}
