//! 状態を見る表示(`Narrate::event_in`)と、静かな操作の行を省く整形ログ(`Format::Brief`)。

use omochabox_runtime::cli::{describe, Entry};
use omochabox_runtime::report::EventOf;
use omochabox_runtime::{Format, Narrate};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Stage {
    pub number: u32,
    pub x: i32,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// 台詞の番号だけ(面の番号は持たない)
    Talk {
        line: u32,
    },
    Cleared,
}

pub type Outcome = omochabox::Outcome<Stage, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 動くだけ(イベントは出ない)
    #[rule(command)]
    pub fn input(state: Stage, dx: i32) -> Outcome {
        Outcome::unchanged(Stage {
            x: state.x + dx,
            ..state
        })
    }

    #[rule(command)]
    pub fn talk(state: Stage, line: u32) -> Outcome {
        Outcome::only_event(state, Event::Talk { line })
    }

    #[rule(command)]
    pub fn clear(state: Stage) -> Outcome {
        Outcome::only_event(
            Stage {
                number: state.number + 1,
                ..state
            },
            Event::Cleared,
        )
    }
}

/// 台詞は「面の番号 × 台詞の番号」で引く。面の番号は状態から読む
const LINES: [[&str; 2]; 2] = [
    ["1面のはじめ", "1面のおわり"],
    ["2面のはじめ", "2面のおわり"],
];

pub struct Text;

impl Narrate for Text {
    type Rules = rules::Rules;
    const STEP: &'static str = "f";
    fn event(event: &EventOf<Self>) -> String {
        format!("{event:?}")
    }
    fn event_in(event: &Event, state: &Stage) -> String {
        match event {
            Event::Talk { line } => LINES[state.number as usize][*line as usize].to_string(),
            Event::Cleared => format!("{}面へ", state.number + 1),
        }
    }
    fn state(state: &Stage) -> Vec<String> {
        vec![format!("x = {}", state.x)]
    }
}

const SCRIPT: &str = "talk 0\ninput 1\ninput 1\ntalk 1\nclear\ninput -1\ntalk 0\nshow\n";

#[test]
fn 表示は起きた直後の状態から文脈を読める() {
    let log = Entry::new::<Text>("stage")
        .render(SCRIPT, Format::Text)
        .unwrap();
    assert!(log.contains("・1面のはじめ"), "{log}");
    assert!(log.contains("・1面のおわり"), "{log}");
    assert!(log.contains("・2面へ"), "{log}");
    assert!(log.contains("・2面のはじめ"), "{log}");
}

#[test]
fn 簡潔な整形ログはイベントを出さなかった操作の行を省く() {
    omochabox::Lang::En.set();
    let entry = Entry::new::<Text>("stage");
    let brief = entry.render(SCRIPT, Format::Brief).unwrap();
    assert_eq!(
        brief,
        "[f   0] > talk 0  (line 1)\n         ・1面のはじめ\n\
         [f   0] > talk 1  (line 4)\n         ・1面のおわり\n\
         [f   0] > clear  (line 5)\n         ・2面へ\n\
         [f   0] > talk 0  (line 7)\n         ・2面のはじめ\n\
         [f   0] > show  (line 8)\n         → x = 1\n"
    );
    // 省いても状態は変わらない(省くのは表示だけ)。通常の整形ログには操作の行が全部出る
    let text = entry.render(SCRIPT, Format::Text).unwrap();
    assert!(text.contains("> input 1  (line 2)"), "{text}");
    assert_eq!(text.lines().count(), brief.lines().count() + 3);
}

#[test]
fn コマンドの一覧は変わらない() {
    assert!(describe::<Text>().contains("input dx"));
}
