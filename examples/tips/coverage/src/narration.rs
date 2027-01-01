//! 表示文言と登録表(ルールの外)。

use crate::{rules::Rules, Event, Reason, Safe};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// 登録表。台本は `scenarios/*.scn`。
pub const ENTRIES: &[Entry] = &[Entry::new::<SafeText>("safe")];

/// 金庫の表示。
pub struct SafeText;

impl Narrate for SafeText {
    type Rules = Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::CodeSet => "番号を決めた".into(),
            Event::Opened => "開いた".into(),
            Event::Wrong { left } => format!("ちがう(あと{left}回)"),
            Event::LockedOut => "締め出された".into(),
            Event::Ignored {
                reason: Reason::Finished,
            } => "(無視: もう終わった)".into(),
            Event::Ignored {
                reason: Reason::TooLong,
            } => "(無視: 4桁まで)".into(),
        }
    }

    fn state(s: &Safe) -> Vec<String> {
        vec![format!("{:?} まちがい{}回", s.phase, s.misses)]
    }
}
