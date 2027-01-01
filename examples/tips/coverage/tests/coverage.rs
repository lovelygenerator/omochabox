//! 網羅のテスト(1本にまとめる)。Fuzz・台本・手書きのテストのイベントを足し合わせて確かめる。

use omochabox::Arg;
use omochabox_runtime::testing::{Coverage, Driver, Fuzz};
use safe::rules::{Command, Rules};
use safe::{Event, Reason, Safe};
use std::fs;

#[test]
fn 全コマンドと全イベントと全理由と全結果がどこかで出る() {
    // イベントの種類(列挙子の名前)は何もしなくても数える。
    // ラベル(種類より細かい区別)は最初に1回だけ登録する。どの入口のイベントも同じ関数で数える
    let mut cover = Coverage::<Rules>::new().labeler(|e| match e {
        Event::Ignored { reason } => Some(format!("ignored:{reason}")),
        _ => None,
    });

    // 1) ランダムな操作(番号は 0 のまま。0〜3 を入れるので、開くことも締め出されることもある)
    let runs = Fuzz::<Rules>::new()
        .seeds(0..30)
        .steps(10)
        .command(|rng, _| Command::Enter {
            code: rng.below(4) as u32,
        })
        .run();
    cover.add_runs(&runs);

    // 2) 台本(scenarios/*.scn。初期状態から流して、コマンド・イベント・決着を数える)
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|x| x == "scn") {
            cover
                .run_scenario(&fs::read_to_string(&path).unwrap())
                .unwrap();
        }
    }

    // 3) 手書きのテストで起こしたイベント(ランダムでは出にくい「4桁より大きい番号」)
    let mut d = Driver::<Rules>::new(Safe::default());
    d.command(Command::Enter { code: 10_000 });
    cover.add_events(d.events());

    cover.assert_all_commands(); // 仕込みの set_code は数えない
    cover.assert_events(&["Opened", "Wrong", "LockedOut", "Ignored"]); // 仕込みの CodeSet は求めない
    cover.assert_labels_each(Reason::ALL, |r| format!("ignored:{r}"));
    cover.assert_results(&["opened", "locked_out"]);
}

#[test]
fn 台本のログが期待どおり() {
    omochabox_runtime::testing::assert_snapshots(
        concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios"),
        |path, source| {
            safe::ENTRIES[0]
                .run(source)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        },
    );
}
