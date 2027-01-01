//! かえるの川わたりの画面を起動する。画面の中身は `lib.rs`。
//!
//! 使い方:
//!   cargo run -p tutorial-frog-view                                                # 自分で遊ぶ
//!   cargo run -p tutorial-frog-view -- examples/tutorial/01-frog/scenarios/clear.scn  # 台本を再生
//!   cargo run -p tutorial-frog-view -- <台本> --shot 120 out.png                   # 120 ティック目を画像に保存して終了
//!
//! 操作: 矢印キー / WASD = 跳ぶ / Enter = 始める / Space = 一時停止 / R = 最初から

use omochabox_runtime::ValueRuntime;
use tutorial_frog::frog::rules::Rules;
use tutorial_frog_view::{run, window_conf};

#[macroquad::main(window_conf)]
async fn main() {
    // 使うランタイムはここで選ぶ
    run(ValueRuntime::<Rules>::default).await;
}
