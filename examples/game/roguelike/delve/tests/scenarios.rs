//! シナリオのスナップショットテスト。
//! `scenarios/*.scn` を実行したログが、`*.expected.txt` と一致することを確認する。
//! `play_*.scn` だけはプレイヤー視点(`--as player`)で、ほかは審判視点で実行する。
//! ルールを意図して変えたときは `BLESS=1 cargo test -p game-roguelike-delve --test scenarios` で更新し、
//! 差分(ログの変化)を目で確認してからコミットする。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use game_roguelike_delve::delve::rules::Rules;
use game_roguelike_delve::ENTRIES;
use omochabox::RuleSet;
use omochabox_runtime::scenario::header;
use omochabox_runtime::testing::assert_snapshots;
use omochabox_runtime::Format;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scenarios")
}

fn scenario_paths() -> Vec<PathBuf> {
    omochabox_runtime::testing::scenario_paths(concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios"))
}

/// プレイヤー視点の台本(先頭に `#!as player`)か。
fn is_play(path: &Path) -> bool {
    let source = fs::read_to_string(path).unwrap();
    header(&source).unwrap().role.is_some()
}

/// プレイヤーから見たログ(`--as player`)。
fn player(source: &str, format: Format) -> String {
    ENTRIES[0]
        .render_as(source, format, "player")
        .expect("役割つきで登録している")
        .unwrap()
}

/// 台本を審判(`as_player` が偽)かプレイヤーから見たログにする。
fn render_with(path: &Path, as_player: bool) -> String {
    let source = fs::read_to_string(path).unwrap();
    if as_player {
        player(&source, Format::Text)
    } else {
        ENTRIES[0]
            .render(&source, Format::Text)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }
}

/// 台本の先頭の指定(`#!as`)どおりに流す。
fn render(path: &Path) -> String {
    let source = fs::read_to_string(path).unwrap();
    ENTRIES[0]
        .run(&source)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn すべてのシナリオのログが期待どおり() {
    assert_snapshots(
        concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios"),
        |path, _| render(path),
    );
}

/// 完成の定義: プレイヤー視点のログに、未識別の種類の本当の名前と、視界の外の敵・湧き・ワープが出ない。
#[test]
fn プレイヤー視点のログに隠れた情報が出ない() {
    let play = render_with(&root().join("play_view.scn"), true);
    let referee = render_with(&root().join("play_view.scn"), false);
    // 拾った未識別の薬: プレイヤーには見た目の名前だけ
    assert!(play.contains("しろい薬 を拾った"));
    assert!(!play.contains("眠り薬"));
    assert!(referee.contains("眠り薬(しろい薬) を拾った"));
    // 湧いた敵(審判のみ)
    assert!(referee.contains("に湧いた"));
    assert!(!play.contains("湧いた"));
    // 視界の外の敵: 審判の状態には出るが、プレイヤーの状態には出ない
    assert!(referee.contains("敵: m1 "));
    assert!(!play.contains("m1 "));

    // こそどろのワープ先(審判のみ)
    let thief = root().join("thief.scn");
    let (r, p) = (render_with(&thief, false), render_with(&thief, true));
    assert!(r.contains("へワープした") && !p.contains("へワープした"));
    assert!(p.contains("を盗まれた"));
}

/// 完成の定義: 全コマンド(仕込みを含む)が台本で1回以上使われ、`start` から クリアと死亡の両方に届く。
#[test]
fn 台本で全コマンドとクリアと死亡が出る() {
    omochabox::Lang::En.set();
    let mut used = BTreeSet::new();
    let mut logs = String::new();
    for path in scenario_paths() {
        for line in fs::read_to_string(&path).unwrap().lines() {
            if let Some(w) = line.split_whitespace().next() {
                used.insert(w.to_string());
            }
        }
        logs.push_str(&render(&path));
    }
    for c in Rules::COMMANDS {
        assert!(used.contains(c.name), "{} を使う台本がない", c.name);
    }
    assert!(logs.contains("finished: clear ("));
    assert!(logs.contains("finished: dead ("));
    for reason in [
        "開始前",
        "もう始まっている",
        "通れない",
        "階段の上ではない",
        "その番号の持ち物はない",
        "杖は zap で振る",
        "武器・盾は equip で装備する",
        "使えない",
        "杖ではない",
        "装備中は投げられない",
        "ここには置けない",
        "装備できない",
        "そこには置けない",
        "持ち物がいっぱい",
        "その階はない",
        "終了した後",
    ] {
        assert!(
            logs.contains(&format!("(無視: {reason})")),
            "Ignored({reason}) が台本に出ない"
        );
    }
}

/// プレイヤー視点の jsonl に、未識別の本当の種類や審判だけのイベントが出ない。
/// 未識別のアイテム(`known: false`)は `item: None` に伏せてある。同じ台本の審判視点には本当の種類が出る
/// (伏せていることを確かめる比較)。
#[test]
fn プレイヤー視点の_jsonl_に隠れ情報が出ない() {
    let mut dropped = 0;
    let mut redacted = 0;
    for path in scenario_paths().into_iter().filter(|p| is_play(p)) {
        let source = fs::read_to_string(&path).unwrap();
        let player = player(&source, Format::JsonLines);
        let referee = ENTRIES[0].render(&source, Format::JsonLines).unwrap();
        assert!(
            unknown_notes(&referee).any(|n| n.contains("item: Some")),
            "{}: 比較の前提(審判には未識別の本当の種類が見える)",
            path.display()
        );
        for note in unknown_notes(&player) {
            assert!(
                note.contains("item: None"),
                "{}: プレイヤー視点の jsonl に未識別の本当の種類が出ている: {note}",
                path.display()
            );
            redacted += 1;
        }
        for name in ["Warped", "Spawned"] {
            assert!(!player.contains(name), "{}: {name}", path.display());
        }
        let events = |log: &str| {
            log.lines()
                .filter(|l| l.contains(r#""type":"event""#))
                .count()
        };
        assert!(events(&player) <= events(&referee), "{}", path.display());
        dropped += events(&referee) - events(&player);
    }
    assert!(dropped > 0, "審判だけのイベントがどの台本でも落ちていない");
    assert!(redacted > 0, "未識別のアイテムがどの台本にも出ていない");
}

/// ログの中の、未識別(`known: false`)の `ItemNote { … }`(`look:` の手前まで)の並び。
fn unknown_notes(log: &str) -> impl Iterator<Item = &str> {
    log.split("ItemNote {")
        .skip(1)
        .map(|rest| &rest[..rest.find("look:").unwrap_or(rest.len())])
        .filter(|note| note.contains("known: false"))
}
