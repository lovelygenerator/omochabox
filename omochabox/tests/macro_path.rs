//! `#[rules]` の生成コードが、omochabox の外のクレートから使えること。
//! 結合テストは別クレートとしてコンパイルされるので、利用者と同じ立場で確かめられる。

use omochabox::RuleSet;

/// omochabox を別名で参照する場合(再公開・依存名の変更)。
mod reexported {
    pub use omochabox as engine;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Lamp {
    on: bool,
    steps: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Switched(bool),
}

pub type Outcome = omochabox::Outcome<Lamp, Event>;

#[omochabox::rules]
pub mod lamp {
    use super::*;

    #[rule(command)]
    pub fn switch(state: Lamp, on: bool) -> Outcome {
        Outcome::only_event(Lamp { on, ..state }, Event::Switched(on))
    }

    #[rule(on_step, order = 1)]
    pub fn count(state: Lamp) -> Outcome {
        Outcome::unchanged(Lamp {
            steps: state.steps + 1,
            ..state
        })
    }
}

#[omochabox::rules(crate = crate::reexported::engine)]
pub mod lamp_via_alias {
    use super::*;

    #[rule(command)]
    pub fn switch(state: Lamp, on: bool) -> Outcome {
        Outcome::only_event(Lamp { on, ..state }, Event::Switched(on))
    }
}

#[test]
fn 外部クレートからルール集合を宣言して使える() {
    let command = lamp::Rules::parse_command("switch", &["true"]).unwrap();
    assert_eq!(<lamp::Rules as RuleSet>::command_name(&command), "switch");
    let out = <lamp::Rules as RuleSet>::handle(Lamp::default(), command);
    assert!(out.state.on);
    assert_eq!(out.events, vec![Event::Switched(true)]);

    let step = &<lamp::Rules as RuleSet>::ON_STEP[0];
    assert_eq!((step.name, step.order), ("count", 1));
    assert_eq!((step.apply)(out.state).state.steps, 1);
}

#[test]
fn crate指定で別名のパスを使える() {
    let out = lamp_via_alias::Rules::handle(
        Lamp::default(),
        lamp_via_alias::Command::Switch { on: true },
    );
    assert!(out.state.on);
    assert!(lamp_via_alias::Rules::ON_STEP.is_empty());
}

#[test]
fn コマンドを文字列にして読み直すと元に戻る() {
    let command = lamp::Command::Switch { on: true };
    let line = <lamp::Rules as RuleSet>::format_command(&command);
    assert_eq!(line, "switch true");
    let words: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(
        lamp::Rules::parse_command(words[0], &words[1..]).unwrap(),
        command
    );
}
