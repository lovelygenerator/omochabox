use lamp::narration::LampText;
use lamp::rules::Rules;
use omochabox_runtime::{report::run, DebugText, Format, ValueRuntime};

const SCENARIO: &str = include_str!("../scenarios/lamp.scn");

fn render<N: omochabox_runtime::Narrate<Rules = Rules>>(format: Format) -> String
where
    lamp::Event: std::fmt::Debug,
{
    run::<N, _>(SCENARIO, ValueRuntime::<Rules>::default(), format).unwrap()
}

#[test]
fn 文言つきの表示は日本語のログになる() {
    let text = render::<LampText>(Format::Text);
    println!("{text}");
    assert!(text.contains("ぱっと点いた"), "{text}");
    assert!(text.contains("明るさ 5/5"), "{text}");
    assert!(text.contains("消灯"), "{text}");
}

#[test]
fn 文言を書かなくても既定の表示で動く() {
    let text = render::<DebugText<Rules>>(Format::Text);
    assert!(text.contains("TurnedOn"), "{text}");
    assert!(text.contains("Dimmed { level: 5 }"), "{text}");
}

#[test]
fn jsonlは1行1レコードで機械が読める() {
    let jsonl = render::<LampText>(Format::JsonLines);
    println!("{jsonl}");
    assert!(!jsonl.is_empty());
    for line in jsonl.lines() {
        assert!(line.starts_with('{') && line.ends_with('}'), "{line}");
    }
    // 日本語の文言ではなく、イベントの値(Debug 表記)も含まれる
    assert!(jsonl.contains("TurnedOn"), "{jsonl}");
}

/// ルールは表示を知らない: 同じ実行を、別の表示の型で出し直せる。
#[test]
fn 同じ実行を別の表示で出し直せる() {
    assert_ne!(
        render::<LampText>(Format::Text),
        render::<DebugText<Rules>>(Format::Text)
    );
}
