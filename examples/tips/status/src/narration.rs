//! 表示文言と登録表(ルールの外)。

use crate::{rules::Rules, Candles, Event};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// 登録表。台本は `scenarios/*.scn`。
pub const ENTRIES: &[Entry] = &[Entry::new::<CandlesText>("candles")];

/// ろうそくの表示。
pub struct CandlesText;

impl Narrate for CandlesText {
    type Rules = Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Lit { count } => format!("{count}本に火をつけた"),
            Event::Blown { left } => format!("1本吹き消した(残り{left}本)"),
            Event::Cleared => "全部吹き消した".into(),
            Event::BurnedOut => "燃え尽きた".into(),
            Event::Ignored => "(無視)".into(),
        }
    }

    fn state(s: &Candles) -> Vec<String> {
        vec![format!(
            "{:?} 燃えている{}本 吹き消した{}本 t{}",
            s.phase, s.lit, s.blown, s.ticks
        )]
    }
}
