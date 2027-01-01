use omochabox_runtime::diagram::Diagram;
use std::fs;
use std::path::Path;
use turnstile::rules::{Command, Rules};
use turnstile::Gate;

fn diagram() -> String {
    Diagram::<Rules>::new()
        .start(Gate::default())
        .commands([Command::Coin, Command::Push])
        .label(|g| match g {
            Gate::Locked => "閉".to_string(),
            Gate::Unlocked => "開".to_string(),
        })
        // 状態が変わらない遷移(自己ループ)は既定で描かない。描きたければ true
        .self_loops(false)
        .mermaid()
}

/// 図が `gate.mmd` と一致することを確かめる。ルールを変えたら `BLESS=1` で作り直して、差分を目で確かめる。
#[test]
fn 状態遷移図が期待どおり() {
    let actual = diagram();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("gate.mmd");
    if std::env::var("BLESS").is_ok() {
        fs::write(&path, &actual).unwrap();
    }
    let expected = fs::read_to_string(&path)
        .expect("gate.mmd がありません。BLESS=1 で作る")
        .replace("\r\n", "\n");
    assert_eq!(actual, expected);
}

#[test]
fn 到達できる状態は2つ() {
    let d = Diagram::<Rules>::new()
        .start(Gate::default())
        .commands([Command::Coin, Command::Push]);
    assert_eq!(d.state_count(), 2);
}
