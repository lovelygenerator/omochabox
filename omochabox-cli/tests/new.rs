//! `cargo omochabox new` で作ったワークスペースに3つの足場を足し、ビルド・テスト・clippy・整形が通ることを確かめる。
//!
//! 別のワークスペースを組むので遅い。既定では動かさず、CI で `cargo test -p omochabox-cli --test new -- --ignored` で流す。
//! omochabox はこのリポジトリのものを path で使う。

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(dir: &Path, program: &str, args: &[&str], env: &[(&str, &str)]) {
    let out = Command::new(program)
        .args(args)
        .current_dir(dir)
        .envs(env.iter().copied())
        .output()
        .unwrap_or_else(|e| panic!("{program} を起動できません: {e}"));
    assert!(
        out.status.success(),
        "{program} {args:?} が失敗した\n--- stdout\n{}\n--- stderr\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
#[ignore = "別のワークスペースをビルドするので遅い(CI で --ignored を付けて流す)"]
fn 作ったワークスペースに足場を足すとそのまま通る() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo = manifest.join("..").canonicalize().unwrap();
    let target = repo.join("target");
    let work = target.join("omochabox-new-test");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let bin = env!("CARGO_BIN_EXE_cargo-omochabox");
    let repo_s = repo.display().to_string();
    run(
        &work,
        bin,
        &["new", "my-game", "--omochabox-path", &repo_s],
        &[],
    );
    let game = work.join("my-game");
    for (id, name) in [
        ("state-machine", "door"),
        ("cooldown", "turret"),
        ("resource", "purse"),
    ] {
        run(&game, bin, &["pattern", "apply", id, "--name", name], &[]);
    }
    // 依存のビルドはこのリポジトリの target を使い回す
    let target_dir = target.join("omochabox-new-target").display().to_string();
    let env = [("CARGO_TARGET_DIR", target_dir.as_str())];
    run(&game, "cargo", &["fmt", "--check"], &env);
    run(
        &game,
        "cargo",
        &["clippy", "--all-targets", "--", "-D", "warnings"],
        &env,
    );
    // 期待ログはまだないので、作ってから比べる
    let mut bless = env.to_vec();
    bless.push(("BLESS", "1"));
    run(
        &game,
        "cargo",
        &["test", "-p", "my_game_sim", "--test", "scenarios"],
        &bless,
    );
    run(&game, "cargo", &["test"], &env);
    run(
        &game,
        "cargo",
        &[
            "run",
            "-q",
            "-p",
            "my_game_sim",
            "--",
            "door",
            "scenarios/door/door.scn",
        ],
        &env,
    );
}
