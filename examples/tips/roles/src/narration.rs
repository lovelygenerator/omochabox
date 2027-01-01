//! 表示文言と登録表(ルールの外)。伏せた形(`number: None`)の文言も書く。

use crate::{rules::Rules, view, Event, Game, Role, View};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::{Narrate, NarrateAs};

/// 登録表。`Entry::with_roles` で登録すると、CLI の `--as` と台本の `#!as` が使える。
pub const ENTRIES: &[Entry] = &[Entry::with_roles::<HideText>("hide")];

/// 数当ての表示。`Narrate` は審判の `show`、`NarrateAs` は役割から見た `show`。
pub struct HideText;

fn lines(v: &View) -> Vec<String> {
    let number = match (v.hidden, v.number) {
        (false, _) => "まだ".to_string(),
        (true, Some(n)) => n.to_string(),
        (true, None) => "?".to_string(),
    };
    let guess = v.guess.map_or("まだ".to_string(), |g| g.to_string());
    vec![format!("隠した数 {number} / 当てた数 {guess}")]
}

impl Narrate for HideText {
    type Rules = Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Hidden { number: Some(n) } => format!("{n} を隠した"),
            Event::Hidden { number: None } => "数を隠した".into(),
            Event::Guessed { number } => format!("{number} だと言った"),
            Event::Revealed { number, hit: true } => format!("当たり(隠した数は {number})"),
            Event::Revealed { number, hit: false } => format!("はずれ(隠した数は {number})"),
            Event::Ignored { by } => format!("({by} の操作を無視)"),
        }
    }

    fn state(s: &Game) -> Vec<String> {
        lines(&view(s, None))
    }
}

impl NarrateAs for HideText {
    fn state_as(s: &Game, role: &Role) -> Vec<String> {
        lines(&view(s, Some(*role)))
    }
}
