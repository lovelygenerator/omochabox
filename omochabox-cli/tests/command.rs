//! 実行ファイル `cargo-omochabox` の振る舞い。

use std::process::{Command, Stdio};

fn tool() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cargo-omochabox"))
}

#[test]
fn 出力の受け手が先に閉じても異常終了しない() {
    // 読む側がもう終わっているパイプを、標準出力につなぐ
    let mut reader = tool()
        .arg("help")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let closed = reader.stdin.take().unwrap();
    reader.wait().unwrap();
    let out = tool()
        .args(["pattern", "list"])
        .stdout(Stdio::from(closed))
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
}

#[test]
fn そのコマンドで使わない旗は値つきでも断る() {
    for args in [
        &["pattern", "list", "--name", "door"][..],
        &["pattern", "search", "時間", "--dir", "x"],
        &["terms", "--param", "a=b"],
    ] {
        let out = tool().args(args).output().unwrap();
        assert!(!out.status.success(), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("知らない旗"));
    }
}
