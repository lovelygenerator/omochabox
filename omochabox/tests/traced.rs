//! 診断値つきの結果 `Traced`: 診断値はイベントにも状態にも載らず、`handle_traced` だけが返す。

use omochabox::RuleSet;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Board {
    score: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Scored(u32),
    Ignored,
}

/// 1コマンドで処理した段の数(診断値)
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Diag {
    waves: u8,
}

pub type Outcome = omochabox::Outcome<Board, Event>;
pub type Traced = omochabox::Traced<Board, Event, Diag>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 段を `waves` 回処理する。段の数は診断値で返す
    #[rule(command)]
    pub fn chain(state: Board, waves: u8) -> Traced {
        let score = state.score + u32::from(waves);
        Traced::new(
            Outcome::only_event(Board { score }, Event::Scored(score)),
            Diag { waves },
        )
    }

    #[rule(command)]
    pub fn reset(_state: Board) -> Outcome {
        Outcome::unchanged(Board::default())
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Board) -> Outcome {
        Outcome::unchanged(state)
    }

    /// 100 点を超えたら受け付けない
    #[rule(guard)]
    pub fn guard(state: &Board, _command: &Command) -> Option<Event> {
        (state.score > 100).then_some(Event::Ignored)
    }
}

use rules::{Command, Rules};

#[test]
fn handle_は診断値を捨てて結果だけを返す() {
    let out = Rules::handle(Board::default(), Command::Chain { waves: 3 });
    assert_eq!(out.state.score, 3);
    assert_eq!(out.events, [Event::Scored(3)]);
}

#[test]
fn handle_traced_は診断値も返す() {
    let t = Rules::handle_traced(Board::default(), Command::Chain { waves: 3 });
    assert_eq!(t.diag, Diag { waves: 3 });
    assert_eq!(t.outcome.events, [Event::Scored(3)]);
}

#[test]
fn outcome_を返すコマンドと門番の診断値は既定の値() {
    let t = Rules::handle_traced(Board { score: 5 }, Command::Reset);
    assert_eq!(t.diag, Diag::default());
    let t = Rules::handle_traced(Board { score: 500 }, Command::Chain { waves: 1 });
    assert_eq!(t.outcome.events, [Event::Ignored]);
    assert_eq!(t.diag, Diag::default());
}

#[test]
fn 診断値を返さないルール集合の診断値は単位型() {
    #[omochabox::rules]
    mod plain {
        use super::*;
        #[rule(command)]
        pub fn reset(_state: Board) -> Outcome {
            Outcome::unchanged(Board::default())
        }
    }
    let t = plain::Rules::handle_traced(Board { score: 1 }, plain::Command::Reset);
    let () = t.diag;
    assert_eq!(t.outcome.state, Board::default());
}
