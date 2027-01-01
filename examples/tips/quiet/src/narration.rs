//! 表示文言と登録表(ルールの外)。細かい出来事はここで決める。

use crate::{rules::Rules, Clock, Event};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// 登録表。台本は `scenarios/*.scn`。
pub const ENTRIES: &[Entry] = &[Entry::new::<CuckooText>("cuckoo")];

/// 鳩時計の表示。
pub struct CuckooText;

impl Narrate for CuckooText {
    type Rules = Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Ticked { tick } => format!("カチ({tick})"),
            Event::Cuckoo { count } => format!("ポッポー({count}回目)"),
        }
    }

    /// `#!quiet` の台本で省くイベント。毎ステップ起きて筋に関わらないものを真にする。
    fn minor(event: &Event, _: &Clock) -> bool {
        matches!(event, Event::Ticked { .. })
    }

    fn state(s: &Clock) -> Vec<String> {
        vec![format!("{} ステップ / 鳴いた {} 回", s.ticks, s.cuckoos)]
    }
}
