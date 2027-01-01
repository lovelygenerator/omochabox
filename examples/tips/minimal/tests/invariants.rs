use bomb::{rules::Command, rules::Rules, Bomb, Event};
use omochabox_runtime::testing::Fuzz;

/// 不変条件(= 仕様)。崩れたら理由を返す。
fn check(before: &Bomb, after: &Bomb, events: &[Event]) -> Result<(), String> {
    if before.exploded && after != before {
        return Err("爆発した後に状態が変わった".into());
    }
    if after.exploded && after.fuse.is_some() {
        return Err("爆発したのに導火線が残っている".into());
    }
    if events.contains(&Event::Exploded) != (!before.exploded && after.exploded) {
        return Err("Exploded と「爆発した」が一致しない".into());
    }
    Ok(())
}

#[test]
fn ランダムな操作列でも不変条件が守られる() {
    Fuzz::<Rules>::new()
        .seeds(1..=200)
        .steps(50)
        .command(|rng, _| Command::Light {
            fuse: rng.below(4) as u32,
        })
        .check(check)
        .run();
}

/// 表示文言を書かなくても、既定の表示(`DebugText`)で台本を流せる。
#[test]
fn 既定の表示でも台本を実行できる() {
    use omochabox_runtime::{report::run, DebugText, Format, ValueRuntime};

    let source = include_str!("../scenarios/bomb.scn");
    let out =
        run::<DebugText<Rules>, _>(source, ValueRuntime::<Rules>::default(), Format::Text).unwrap();
    assert!(out.contains("Lit { fuse: 3 }"), "{out}");
    assert!(out.contains("Exploded"), "{out}");
}

/// ルールから状態遷移図(Mermaid)を自動で作れる。ルールを変えれば図も変わる。
#[test]
fn 状態遷移図をルールから作れる() {
    use omochabox_runtime::diagram::Diagram;

    let text = Diagram::<Rules>::new()
        .start(Bomb::default())
        .commands([Command::Light { fuse: 1 }, Command::Light { fuse: 2 }])
        .label(|b| match (b.exploded, b.fuse) {
            (true, _) => "爆発した".to_string(),
            (false, Some(n)) => format!("燃えている(残り{n})"),
            (false, None) => "火がついていない".to_string(),
        })
        .mermaid();
    println!("{text}");
    assert_eq!(text, include_str!("../bomb.mmd"));
}
