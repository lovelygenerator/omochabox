//! ルール集合の説明を JSON の1行で出す(`Entry::describe_json` / CLI の `--commands --format jsonl`)。

use omochabox::{Outcome, Status};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::{Narrate, Starts};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Count(u32);

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn add(state: Count, n: u32, limit: std::num::NonZeroU32) -> Outcome<Count, u32> {
        let next = (state.0 + n).min(limit.get());
        Outcome::only_event(Count(next), next)
    }

    #[rule(command)]
    pub fn reset(_state: Count) -> Outcome<Count, u32> {
        Outcome::only_event(Count(0), 0)
    }

    #[rule(command, staging)]
    pub fn set(_state: Count, r#value: u32) -> Outcome<Count, u32> {
        Outcome::only_event(Count(value), value)
    }

    #[rule(on_step, order = 2)]
    pub fn later(state: Count) -> Outcome<Count, u32> {
        Outcome::unchanged(state)
    }

    #[rule(on_step, order = 1)]
    pub fn first(state: Count) -> Outcome<Count, u32> {
        Outcome::unchanged(state)
    }

    #[rule(status)]
    pub fn status(state: &Count) -> Status {
        if state.0 >= 10 {
            Status::finished("done")
        } else {
            Status::Running
        }
    }
}

pub struct Text;

impl Narrate for Text {
    type Rules = rules::Rules;
    const STEP: &'static str = "ターン \"1\"";
    fn event(event: &u32) -> String {
        format!("n={event}")
    }
    fn state(state: &Count) -> Vec<String> {
        vec![format!("Count {}", state.0)]
    }
}

impl Starts for Text {
    const STARTS: &'static [&'static str] = &["ten"];
    fn start(name: &str) -> Option<Count> {
        (name == "ten").then_some(Count(10))
    }
}

#[test]
fn 説明はコマンドと引数の型_仕込み_毎ステップのルール_進行の状態_開始局面を_json_の1行で出す() {
    let entry = Entry::new::<Text>("count").starts::<Text>();
    assert_eq!(
        entry.describe_json(),
        concat!(
            r#"{"name":"count","step":"ターン \"1\"","#,
            r#""commands":["#,
            r#"{"name":"add","params":[{"name":"n","type":"u32"},{"name":"limit","type":"std::num::NonZeroU32"}],"staging":false},"#,
            r#"{"name":"reset","params":[],"staging":false},"#,
            r#"{"name":"set","params":[{"name":"value","type":"u32"}],"staging":true}],"#,
            r#""on_step":[{"name":"first","order":1},{"name":"later","order":2}],"#,
            r#""status":true,"clock":false,"roles":null,"starts":["ten"]}"#
        )
    );
}

#[test]
fn 説明は改行を含まない() {
    let entry = Entry::new::<Text>("count");
    assert!(!entry.describe_json().contains('\n'));
    assert!(entry
        .describe_json()
        .ends_with(r#""roles":null,"starts":[]}"#));
}
