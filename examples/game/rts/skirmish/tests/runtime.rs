//! ランタイム(アダプタ)と台本・ログの検証。

use game_rts_skirmish::narration::SkirmishText;
use game_rts_skirmish::skirmish::rules::{Command, Rules};
use game_rts_skirmish::skirmish::{Kind, Team, UnitId};
use game_rts_skirmish::ENTRIES;
use omochabox::Arg;
use omochabox_runtime::cli::find;
use omochabox_runtime::report::run;
use omochabox_runtime::scenario::ScenarioError;
use omochabox_runtime::{replay, Format, Recorded, Runtime, ValueRuntime};

/// 登録名でルール集合を選んで台本を実行する。未登録なら None。
fn render(rules: &str, source: &str, format: Format) -> Option<Result<String, ScenarioError>> {
    find(ENTRIES, rules).map(|entry| entry.render(source, format))
}

#[test]
fn 記録したコマンド列を別のランタイムで再生すると同じ状態になる() {
    let mut live = Recorded::<Rules, _>::new(ValueRuntime::<Rules>::default());
    for i in 0..4 {
        for (team, x) in [(Team::Red, 300), (Team::Blue, 660)] {
            live.command(Command::Spawn {
                team,
                kind: Kind::ALL[i % 3],
                x,
                y: 240 + i as i32 * 40,
            });
        }
    }
    for t in 0..300u32 {
        if t % 15 == 0 {
            let unit = UnitId(1 + t % 8);
            let team = if unit.0 % 2 == 1 {
                Team::Red
            } else {
                Team::Blue
            };
            live.command(Command::Attack {
                team,
                unit,
                x: 480,
                y: 320,
            });
        }
        if t % 40 == 0 {
            live.command(Command::Train {
                team: Team::Red,
                kind: Kind::Archer,
            });
        }
        live.step();
    }
    let replayed = replay::<Rules, _>(live.log(), ValueRuntime::<Rules>::default(), live.tick());
    assert_eq!(replayed.tick(), live.tick());
    assert_eq!(replayed.state(), live.state());
}

#[test]
fn ランタイムを包んでも台本の実行結果は変わらない() {
    let source =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios/battle.scn"))
            .unwrap();
    let plain =
        run::<SkirmishText, _>(&source, ValueRuntime::<Rules>::default(), Format::Text).unwrap();
    let wrapped = run::<SkirmishText, _>(
        &source,
        Recorded::<Rules, _>::new(ValueRuntime::<Rules>::default()),
        Format::Text,
    )
    .unwrap();
    assert_eq!(plain, wrapped);
}

#[test]
fn jsonlは1行1レコードで引用符をエスケープする() {
    let out = render(
        "skirmish",
        "spawn red archer 10 50\nshow\n",
        Format::JsonLines,
    )
    .unwrap()
    .unwrap();
    for line in out.lines() {
        assert!(line.starts_with('{') && line.ends_with('}'), "{line}");
    }
    assert!(out.contains(r#""type":"event""#));
}

#[test]
fn シナリオの書式エラーは行番号つきで返る() {
    let err = |src: &str| render("skirmish", src, Format::Text).unwrap().unwrap_err();
    let e = err("spawn red archer 10 50\ndance u1\n");
    assert_eq!(e.line, 2);
    assert!(e.message.contains("dance"));
    assert_eq!(err("spawn green archer 1 1\n").line, 1);
    assert_eq!(err("@5 show\n@3 show\n").line, 2);
    assert_eq!(err("turn 4\n@2 show\n").line, 2);
    assert!(render("chess", "", Format::Text).is_none());
}
