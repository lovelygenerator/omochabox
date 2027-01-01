//! `#[rule(step_when)]`: on_step を動かす条件を1つだけ宣言する。

use omochabox::{Outcome, RuleSet};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Game {
    paused: bool,
    ticks: u32,
    always: u32,
    finished: bool,
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn pause(state: Game) -> Outcome<Game, &'static str> {
        Outcome::only_event(
            Game {
                paused: !state.paused,
                ..state
            },
            "toggled",
        )
    }

    /// 動かす条件。止めている間・決着の後は動かない
    #[rule(step_when)]
    pub fn running(state: &Game) -> bool {
        !state.paused && !state.finished
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Game) -> Outcome<Game, &'static str> {
        let ticks = state.ticks + 1;
        Outcome::only_event(
            Game {
                ticks,
                finished: ticks >= 3,
                ..state
            },
            "ticked",
        )
    }

    /// 前のルールで決着したら、このルールは動かない(条件はルールごとに調べる)
    #[rule(on_step, order = 2)]
    pub fn after(state: Game) -> Outcome<Game, &'static str> {
        Outcome::only_event(state, "after")
    }

    #[rule(on_step, order = 3, always)]
    pub fn count(state: Game) -> Outcome<Game, &'static str> {
        Outcome::unchanged(Game {
            always: state.always + 1,
            ..state
        })
    }
}

use rules::{Command, Rules};

#[test]
fn 条件が偽の間は_alwaysでないon_stepは状態もイベントも変えない() {
    let paused = Rules::handle(Game::default(), Command::Pause).state;
    let out = Rules::step(paused.clone());
    assert!(out.events.is_empty(), "{:?}", out.events);
    assert_eq!(out.state.ticks, 0);
    assert_eq!(out.state.always, 1, "always のルールは動く");
}

#[test]
fn 条件はルールごとに調べるので_決着した後のルールは動かない() {
    let mut state = Game::default();
    let mut events = Vec::new();
    for _ in 0..5 {
        let out = Rules::step(state);
        events.extend(out.events);
        state = out.state;
    }
    // 3回目の tick で決着し、その回の after は動かない
    assert_eq!(state.ticks, 3);
    assert_eq!(events, ["ticked", "after", "ticked", "after", "ticked"]);
    assert_eq!(state.always, 5);
    // ON_STEP の名前は元の関数名のまま
    let names: Vec<_> = Rules::ON_STEP.iter().map(|r| r.name).collect();
    assert_eq!(names, ["tick", "after", "count"]);
}
