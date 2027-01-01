//! コマンド名・引数名の衝突と予約語。
//! - 引数名がコマンドの関数名や `state`・`line` と同じでも生成コードが壊れない
//! - 予約語は `r#move` か `#[rule(command, name = "…")]` で台本上の名前にできる

use omochabox::RuleSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bag {
    items: Vec<u32>,
    x: i32,
    log: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Added(u32),
    Moved(i32),
    Noted(String),
}

pub type Outcome = omochabox::Outcome<Bag, Event>;

#[omochabox::rules]
pub mod bag {
    use super::*;

    /// 引数名が関数名と同じ。
    #[rule(command)]
    pub fn item(state: Bag, item: u32) -> Outcome {
        let mut next = state;
        next.items.push(item);
        Outcome::only_event(next, Event::Added(item))
    }

    /// 予約語は raw 識別子で書ける。台本では `move`。
    #[rule(command)]
    pub fn r#move(state: Bag, dx: i32) -> Outcome {
        let next = Bag {
            x: state.x + dx,
            ..state
        };
        Outcome::only_event(next, Event::Moved(dx))
    }

    /// 関数名とは別の台本名を付けられる。引数名が内部の変数名と同じでもよい。
    #[rule(command, name = "use")]
    pub fn use_item(state: Bag, line: String, command: u32) -> Outcome {
        let next = Bag {
            log: format!("{line}:{command}"),
            ..state
        };
        Outcome::only_event(next, Event::Noted(line))
    }

    /// 引数名が予約語。
    #[rule(command)]
    pub fn shift(state: Bag, r#type: i32) -> Outcome {
        Outcome::only_event(
            Bag {
                x: state.x + r#type,
                ..state
            },
            Event::Moved(r#type),
        )
    }

    #[rule(on_step, order = 1)]
    pub fn r#loop(state: Bag) -> Outcome {
        Outcome::unchanged(state)
    }
}

type R = bag::Rules;

#[test]
fn 引数名が関数名と同じコマンドを使える() {
    let c = bag::Rules::parse_command("item", &["7"]).unwrap();
    let out = R::handle(Bag::default(), c);
    assert_eq!(out.state.items, vec![7]);
    assert_eq!(out.events, vec![Event::Added(7)]);
}

#[test]
fn 予約語のコマンドは_raw識別子で書き_台本ではmoveになる() {
    let c = bag::Rules::parse_command("move", &["3"]).unwrap();
    assert_eq!(R::command_name(&c), "move");
    assert_eq!(R::format_command(&c), "move 3");
    let out = R::handle(Bag::default(), c);
    assert_eq!(out.state.x, 3);
}

#[test]
fn name指定で台本上の名前を変えられ_内部名と同じ引数名でも動く() {
    let c = bag::Rules::parse_command("use", &["a b", "2"]).unwrap();
    assert_eq!(R::command_name(&c), "use");
    assert_eq!(R::format_command(&c), "use \"a b\" 2");
    let out = R::handle(Bag::default(), c);
    assert_eq!(out.state.log, "a b:2");
    assert!(bag::Rules::parse_command("use_item", &["x", "1"]).is_err());
}

#[test]
fn 予約語の引数名は_引数名の表にはr_なしで出る() {
    let spec = bag::Rules::COMMANDS
        .iter()
        .find(|c| c.name == "shift")
        .unwrap();
    assert_eq!(spec.params, &["type"]);
    let names: Vec<_> = bag::Rules::COMMANDS.iter().map(|c| c.name).collect();
    assert_eq!(names, ["item", "move", "use", "shift"]);
}

#[test]
fn 予約語のステップのルール名はr_なしで出る() {
    assert_eq!(R::ON_STEP[0].name, "loop");
}

/// 未実装の語(`save` / `load` / `seed` など)は予約しないので、そのままコマンド名にできる。
pub mod rpg {
    pub type Outcome = omochabox::Outcome<u32, u32>;

    #[omochabox::rules]
    pub mod rules {
        use super::*;

        #[rule(command)]
        pub fn save(state: u32) -> Outcome {
            Outcome::only_event(state, state)
        }

        #[rule(command)]
        pub fn load(state: u32, slot: u32) -> Outcome {
            let _ = state;
            Outcome::unchanged(slot)
        }

        #[rule(command)]
        pub fn seed(state: u32, value: u32) -> Outcome {
            Outcome::unchanged(state + value)
        }
    }
}

#[test]
fn 未実装の語はコマンド名にできる() {
    let names: Vec<&str> = rpg::rules::Rules::COMMANDS.iter().map(|c| c.name).collect();
    assert_eq!(names, ["save", "load", "seed"]);
    let load = rpg::rules::Rules::parse_command("load", &["3"]).unwrap();
    assert_eq!(rpg::rules::Rules::handle(0, load).state, 3);
    let seed = rpg::rules::Rules::parse_command("seed", &["2"]).unwrap();
    assert_eq!(rpg::rules::Rules::handle(1, seed).state, 3);
    let save = rpg::rules::Rules::parse_command("save", &[]).unwrap();
    assert_eq!(rpg::rules::Rules::handle(5, save).events, [5]);
}
