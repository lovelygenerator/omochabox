//! 表示文言。イベントを足すと、ここの `match` がコンパイルエラーになって書き忘れに気づける。

use crate::{rules::Rules, Event, Lamp, MAX_LEVEL};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::{DebugText, Narrate};

/// 登録表。`lamp` は日本語の文言つき、`lamp-debug` は文言を書かずに `Debug` 表記で出す版。
pub const ENTRIES: &[Entry] = &[
    Entry::new::<LampText>("lamp"),
    Entry::new::<DebugText<Rules>>("lamp-debug"),
];

/// ランプの表示。
pub struct LampText;

impl Narrate for LampText {
    type Rules = Rules;
    /// ステップの呼び名(ログの見出し)
    const STEP: &'static str = "ターン";

    fn event(event: &Event) -> String {
        match event {
            Event::TurnedOn => "ぱっと点いた".to_string(),
            Event::TurnedOff => "消えた".to_string(),
            Event::Dimmed { level } => format!("明るさ {level}/{MAX_LEVEL}"),
        }
    }

    fn state(state: &Lamp) -> Vec<String> {
        vec![if state.on {
            format!("点灯(明るさ {})", state.level)
        } else {
            "消灯".to_string()
        }]
    }
}
