//! 見え方のテスト: 期待ログ(審判・当てる人)と、全部の役割についての伏せ漏れの確認。

use hide::rules::{Command, Rules};
use hide::{Event, Game, Role, ENTRIES};
use omochabox::{RuleSet, Seen, Visibility};
use omochabox_runtime::testing::assert_snapshots;

#[test]
fn すべての台本のログが期待どおり() {
    assert_snapshots(
        concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios"),
        |path, source| {
            ENTRIES[0]
                .run(source)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        },
    );
}

#[test]
fn 隠した数は開くまで隠す人にしか見えない() {
    let out = Rules::handle(Game::default(), Command::Hide { number: 7 });
    for role in Rules::roles(&out.state) {
        for e in &out.events {
            let seen = Rules::event_scope(e).seen_by(Some(&role));
            match role {
                Role::Hider => assert_eq!(seen, Seen::Same),
                _ => assert_eq!(seen, Seen::Other(Event::Hidden { number: None })),
            }
        }
        let line = Rules::command_scope(&Command::Hide { number: 7 }).seen_by(Some(&role));
        assert_eq!(matches!(line, Seen::Same), role == Role::Hider);
    }
}

#[test]
fn 待っている役割が名前で分かる() {
    let s = Game::default();
    assert_eq!(Rules::status(&s).awaiting_roles(), ["hider"]);
    let s = Rules::handle(s, Command::Hide { number: 4 }).state;
    assert_eq!(Rules::status(&s).awaiting_roles(), ["guesser"]);
}
