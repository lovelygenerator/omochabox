use omochabox::{split_line, RuleSet, Wire};
use omochabox_runtime::sync::Snapshot;
use omochabox_runtime::{replay, Recorded, Runtime, ValueRuntime};
use tally::rules::{Command, Rules};
use tally::Tally;

/// 記録しながら遊ぶ。コマンドは「何ステップ目に与えたか」つきで残る。
fn play() -> Recorded<Rules, ValueRuntime<Rules>> {
    let mut rt = Recorded::<Rules, _>::new(ValueRuntime::default());
    rt.command(Command::Add { amount: 5 });
    for tick in 0..20 {
        if tick == 3 {
            rt.command(Command::SetBonus { bonus: 2 });
        }
        if tick == 12 {
            rt.command(Command::Add { amount: 100 });
            rt.command(Command::SetBonus { bonus: 0 });
        }
        rt.step();
    }
    rt
}

#[test]
fn 記録したコマンド列から同じ状態を再現できる() {
    let played = play();
    assert_eq!(played.log().len(), 4);
    let again = replay::<Rules, _>(played.log(), ValueRuntime::default(), played.tick());
    assert_eq!(again.state(), played.state());
    assert_eq!(again.tick(), played.tick());
}

#[test]
fn 途中のティックまでだけ再生できる() {
    let played = play();
    let at_10 = replay::<Rules, _>(played.log(), ValueRuntime::default(), 10);
    assert_eq!(at_10.tick(), 10);
    // 5 + (ティック3から7ステップぶん×2)
    assert_eq!(at_10.state().score, 5 + 7 * 2);
}

#[test]
fn 写しから再開して続きを再生しても最初からの再生と一致する() {
    let played = play();
    // 10ステップ目の写しを取る
    let at_10 = replay::<Rules, _>(played.log(), ValueRuntime::default(), 10);
    let snapshot = at_10.snapshot();
    assert_eq!(snapshot.tick, 10);

    // 写しから始め、同じ記録を渡す。写しより前のコマンドは適用済みとして飛ばされる
    let resumed = replay::<Rules, _>(
        played.log(),
        ValueRuntime::from_snapshot(snapshot),
        played.tick(),
    );
    assert_eq!(resumed.state(), played.state());
}

#[test]
fn 写しは1行の文字列にして保存して読み戻せる() {
    let at_10 = replay::<Rules, _>(play().log(), ValueRuntime::default(), 10);
    let line = at_10.snapshot().to_line();
    println!("{line}");
    let restored: Snapshot<Tally> = Snapshot::from_line(&line).unwrap();
    assert_eq!(restored.tick, 10);
    assert_eq!(&restored.state, at_10.state());
    // 壊れた行は読めない
    assert!(Snapshot::<Tally>::from_line("10 7").is_err());
}

#[test]
fn コマンド列も1行ずつの文字列にして保存して読み戻せる() {
    let played = play();
    // 保存する形: ステップ数 + format_command の1行
    let saved: Vec<String> = played
        .log()
        .iter()
        .map(|(tick, command)| format!("{tick} {}", Rules::format_command(command)))
        .collect();
    let restored: Vec<(u64, Command)> = saved
        .iter()
        .map(|line| {
            let words = split_line(line).unwrap();
            let args: Vec<&str> = words[2..].iter().map(String::as_str).collect();
            (
                words[0].parse().unwrap(),
                Rules::parse_command(&words[1], &args).unwrap(),
            )
        })
        .collect();
    assert_eq!(restored, played.log());
}
