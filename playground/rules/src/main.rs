//! かえるの川わたりの画面を、yomi で書き換えたルールで動かす。画面は見本の `view/` のものをそのまま使う。
//!
//! ルールは `rules.yomi` から読む(ブラウザでは、ページが欄の中身を渡す)。手元で試すとき:
//!   cp omochabox-yomi/tests/frog/frog.yomi rules.yomi
//!   cargo run --manifest-path playground/rules/Cargo.toml -- examples/tutorial/01-frog/scenarios/clear.scn

use std::rc::Rc;

use macroquad::prelude::{error, load_string};
use playground_rules::{compile, FrogGame, ScriptRuntime};
use tutorial_frog_view::{run, window_conf};

/// 理由をログに出して止まる(panic の文はブラウザに届かない。`playground/src/game.js` が `stopped: ` の後ろを拾う)。
fn stop(reason: &str) -> ! {
    error!("stopped: {}", reason);
    panic!("{reason}")
}

#[macroquad::main(window_conf)]
async fn main() {
    // 誤りの文の言葉。手元で動かすときはファイルがないので、日本語になる
    let lang = load_string("lang").await.unwrap_or_default();
    playground_rules::set_english(u32::from(lang == "en"));
    let rules = load_string("rules.yomi")
        .await
        .unwrap_or_else(|e| stop(&format!("rules.yomi を読めません: {e}")));
    let script = Rc::new(compile::<FrogGame>(&rules).unwrap_or_else(|e| stop(&e)));
    run(move || ScriptRuntime::<FrogGame>::new(script.clone(), |e| stop(&e))).await;
}
