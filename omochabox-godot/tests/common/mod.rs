//! 本物の Godot を画面なしで動かし、台本の結果を Rust だけのときと比べる道具(見本の `tests/godot.rs` が使う)。
//!
//! 各見本の `project/check.gd` は、台本ごとに `scenario <名前>`・`event <ティック> <種類>`・`end <最後の状態>` の行を出す。

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use omochabox::RuleSet;
use omochabox_runtime::{scenario, Runtime, ValueRuntime};

/// 最後のコマンドの後に進めるティックの数。
pub const TAIL: u64 = 200;

/// check.gd と同じ形の出力を、Godot なしで作る。`event` は出来事の種類(見えなければ `None`)、
/// `end` は最後の状態の行の中身。
pub fn native<R: RuleSet>(
    path: &Path,
    event: impl Fn(&R::Event) -> Option<String>,
    end: impl Fn(&R::State) -> String,
) -> Vec<String>
where
    R::State: Default,
{
    let source = std::fs::read_to_string(path).unwrap();
    let commands = scenario::commands::<R>(&source).unwrap();
    // Host は、コマンドが残っている間だけ「再生中」。最後のコマンドのティックの次から TAIL 進む
    let last = commands.last().map_or(0, |(tick, _)| tick + 1);
    let mut commands = commands.into_iter().peekable();
    let mut sim = ValueRuntime::<R>::default();
    let name = path.file_name().unwrap().to_str().unwrap();
    let mut out = vec![format!("scenario {name}")];
    while sim.tick() < last + TAIL {
        let mut events = Vec::new();
        while let Some((_, c)) = commands.next_if(|(t, _)| *t <= sim.tick()) {
            events.extend(sim.command(c));
        }
        events.extend(sim.step());
        // シグナルはステップを進めた後に出る
        let kinds = events.iter().filter_map(&event);
        out.extend(kinds.map(|kind| format!("event {} {kind}", sim.tick())));
    }
    out.push(format!("end {} {}", sim.tick(), end(sim.state())));
    out
}

fn run(project: &str, args: &[&str]) -> Output {
    let godot = std::env::var("GODOT").expect("環境変数 GODOT に Godot の実行ファイルを渡す");
    Command::new(godot)
        .args(["--headless", "--path", project])
        .args(args)
        .output()
        .expect("Godot を起動できません")
}

/// `project` の check.gd で台本を流し、結果の行を返す。
pub fn godot(project: &str, scenarios: &[PathBuf]) -> Vec<String> {
    // 拡張とクラスの一覧(.godot/)を作る。Godot 4.7・4.8 は、拡張を初めて見つけた --import の
    // 終了処理で異常終了することがある(一覧は書き終わっている)。終了コードではなく、一覧ができたかで確かめる
    let import = run(project, &["--import"]);
    let list = Path::new(project).join(".godot/extension_list.cfg");
    assert!(list.exists(), "{}", String::from_utf8_lossy(&import.stderr));

    let tail = TAIL.to_string();
    let mut args = vec!["--script", "check.gd", "--", &tail];
    args.extend(scenarios.iter().map(|p| p.to_str().unwrap()));
    let out = run(project, &args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && !stderr.contains("ERROR"),
        "{stderr}"
    );
    let prefixes = ["scenario ", "event ", "end ", "error "];
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| prefixes.iter().any(|p| l.starts_with(p)))
        .map(str::to_string)
        .collect()
}
