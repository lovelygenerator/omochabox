//! `#[rule(guard)]`: 全部のコマンドの前の共通の判定を1つだけ宣言する。

use omochabox::RuleSet;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Game {
    score: u32,
    over: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Scored(u32),
    Ended,
    Reset,
    Ignored(&'static str),
}

pub type Outcome = omochabox::Outcome<Game, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn score(state: Game, points: u32) -> Outcome {
        let score = state.score + points;
        Outcome::only_event(Game { score, ..state }, Event::Scored(score))
    }

    #[rule(command)]
    pub fn finish(state: Game) -> Outcome {
        Outcome::only_event(
            Game {
                over: true,
                ..state
            },
            Event::Ended,
        )
    }

    /// 決着の後でも受け付ける(門番で通す)
    #[rule(command, staging)]
    pub fn reset(_state: Game) -> Outcome {
        Outcome::only_event(Game::default(), Event::Reset)
    }

    /// 決着の後は `reset` 以外を無視する
    #[rule(guard)]
    pub fn guard(state: &Game, command: &Command) -> Option<Event> {
        match command {
            Command::Reset => None,
            _ if state.over => Some(Event::Ignored("game_over")),
            _ => None,
        }
    }
}

use rules::{Command, Rules};

#[test]
fn 門番が通せばコマンドのルールが動く() {
    let out = Rules::handle(Game::default(), Command::Score { points: 3 });
    assert_eq!(out.state.score, 3);
    assert_eq!(out.events, [Event::Scored(3)]);
}

#[test]
fn 門番が止めたら状態を変えずにそのイベントだけを返す() {
    let over = Rules::handle(Game::default(), Command::Finish).state;
    let out = Rules::handle(over.clone(), Command::Score { points: 3 });
    assert_eq!(out.state, over);
    assert_eq!(out.events, [Event::Ignored("game_over")]);
    let out = Rules::handle(over.clone(), Command::Finish);
    assert_eq!(out.events, [Event::Ignored("game_over")]);
}

#[test]
fn 門番はコマンドを見て通すかを決められる() {
    let over = Rules::handle(Game::default(), Command::Finish).state;
    let out = Rules::handle(over, Command::Reset);
    assert_eq!(out.state, Game::default());
    assert_eq!(out.events, [Event::Reset]);
}

#[test]
fn ルール関数を直接呼べば門番は通らない() {
    let over = Game {
        score: 0,
        over: true,
    };
    let out = rules::score(over, 1);
    assert_eq!(out.events, [Event::Scored(1)]);
}
