//! 表示文言(ルールの外)と、CLI・テストが名前で選ぶ登録表。

use crate::{rules::Rules, Event, Machine};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// 登録表。台本は `scenarios/*.scn`。
pub const ENTRIES: &[Entry] = &[Entry::new::<VendingText>("vending")];

/// 自動販売機の表示。
pub struct VendingText;

impl Narrate for VendingText {
    type Rules = Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Credited { total } => format!("{total}円入っている"),
            Event::Sold { change } => format!("売れた(おつり{change}円)"),
            Event::NeedMore { short } => format!("あと{short}円足りない"),
            Event::SoldOut => "売り切れ".to_string(),
            Event::Refilled { stock } => format!("補充した(在庫{stock})"),
        }
    }

    fn state(state: &Machine) -> Vec<String> {
        vec![format!(
            "入金{}円 / 在庫{} / 売れた{}",
            state.credit, state.stock, state.sold
        )]
    }
}
