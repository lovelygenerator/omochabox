//! 表示文言と登録表(ルールの外)。

use crate::{rules::Rules, Event, Oven};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// 登録表。台本は `scenarios/*.scn`。
pub const ENTRIES: &[Entry] = &[Entry::new::<OvenText>("oven")];

/// オーブンの表示。見出しの呼び名は「分」(時計を宣言すると、見出しの数が時刻になる)。
pub struct OvenText;

impl Narrate for OvenText {
    type Rules = Rules;
    const STEP: &'static str = "分";

    fn event(event: &Event) -> String {
        match event {
            Event::Started => "焼き始めた".into(),
            Event::Peeked { needed } => format!("のぞいた(焼き上がりは {needed} 分に)"),
            Event::Baked => "焼き上がった".into(),
            Event::Ignored => "(無視)".into(),
        }
    }

    fn state(s: &Oven) -> Vec<String> {
        vec![format!(
            "{} 分 / 焼き上がり {} 分 / のぞいた {} 回",
            s.minutes, s.needed, s.peeks
        )]
    }
}
