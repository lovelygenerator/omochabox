//! 表示文言・開始局面・登録表(ルールの外)。

use crate::{rules::Rules, Board, Event};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::{Narrate, Starts};

/// 登録表。`.starts::<表示の型>()` で開始局面を登録すると、`#!from` / `--from` が使える。
pub const ENTRIES: &[Entry] = &[Entry::new::<SugorokuText>("sugoroku").starts::<SugorokuText>()];

/// すごろくの表示。
pub struct SugorokuText;

impl Narrate for SugorokuText {
    type Rules = Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Started => "始めた".into(),
            Event::Moved { roll, to } => format!("{roll} が出て {to} マス目へ"),
            Event::BackToStart => "ふりだしに戻る".into(),
            Event::Goal => "あがり".into(),
            Event::Ignored => "(無視)".into(),
        }
    }

    fn state(s: &Board) -> Vec<String> {
        vec![format!("{} マス目 / 振った {} 回", s.at, s.rolls)]
    }
}

/// 名前つきの開始局面。同じ名前からは毎回同じ局面を作る(期待ログを固定できる)。
impl Starts for SugorokuText {
    const STARTS: &'static [&'static str] = &["near_goal"];

    fn start(name: &str) -> Option<Board> {
        match name {
            "near_goal" => Some(Board::near_goal()),
            _ => None,
        }
    }
}
