//! 五目並べのルール(SPEC 3〜9 章)。並びと禁じ手の判定は `gomoku/board.rs`。

pub mod board;

pub use board::{Board, Foul, Layout, Point, Rule, Side, SIZE};

/// 受け付けなかった理由(SPEC 4 章)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Ignore {
    /// その交点にはもう石がある
    Occupied,
    /// 禁じ手: 6つ以上並ぶ(長連)
    Overline,
    /// 禁じ手: 四が2つ以上できる(四四)
    DoubleFour,
    /// 禁じ手: 三が2つ以上できる(三三)
    DoubleThree,
    /// 石を置いた後は、禁じ手の設定を変えられない
    Started,
    /// 決着した後
    GameOver,
}

impl From<Foul> for Ignore {
    fn from(foul: Foul) -> Self {
        match foul {
            Foul::Overline => Ignore::Overline,
            Foul::DoubleFour => Ignore::DoubleFour,
            Foul::DoubleThree => Ignore::DoubleThree,
        }
    }
}

/// 決着の理由。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Reason {
    /// 並べた
    Five,
    /// 手番の側に置ける交点がない
    NoMoves,
    /// 投了
    Resign,
}

/// 決着の中身。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct End {
    /// 勝者(引き分けは `None`)
    pub winner: Option<Side>,
    /// 理由
    pub reason: Reason,
}

/// 状態全体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gomoku {
    /// 盤
    pub board: Board,
    /// 禁じ手の設定
    pub rule: Rule,
    /// 手番
    pub turn: Side,
    /// 置いた石の数
    pub moves: u8,
    /// 決着(まだなら `None`)
    pub end: Option<End>,
}

impl Default for Gomoku {
    fn default() -> Self {
        Gomoku {
            board: Board::default(),
            rule: Rule::Free,
            turn: Side::Black,
            moves: 0,
            end: None,
        }
    }
}

impl Gomoku {
    /// 手番の側が置ける交点(読む順)。決着の後は空。
    pub fn legal_moves(&self) -> Vec<Point> {
        if self.end.is_some() {
            return Vec::new();
        }
        Board::points()
            .filter(|&at| self.board.is_legal(self.rule, self.turn, at))
            .collect()
    }

    /// 手番の側が禁じ手で置けない交点(読む順)。表示用。
    pub fn fouls(&self) -> Vec<Point> {
        if self.end.is_some() {
            return Vec::new();
        }
        Board::points()
            .filter(|&at| {
                self.board.at(at).is_none() && !self.board.is_legal(self.rule, self.turn, at)
            })
            .collect()
    }
}

/// 出来事(SPEC 6 章)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// 禁じ手の設定を決めた
    Started {
        /// 設定
        rule: Rule,
    },
    /// 置いた
    Placed {
        /// 置いた側
        side: Side,
        /// 交点
        at: Point,
    },
    /// 5つ以上並んだ
    Lined {
        /// 並べた側
        side: Side,
        /// 並んだ交点
        points: Vec<Point>,
    },
    /// 決着した
    Finished {
        /// 勝者(引き分けは `None`)
        winner: Option<Side>,
        /// 理由
        reason: Reason,
    },
    /// 盤を仕込んだ
    SetUp {
        /// 禁じ手の設定
        rule: Rule,
        /// 手番
        turn: Side,
    },
    /// 受け付けなかった
    Ignored {
        /// 理由
        reason: Ignore,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Gomoku, Event>;

fn ignored(state: Gomoku, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { reason })
}

/// R-012 手番の側に置ける交点がなければ引き分け。
fn settle(state: Gomoku) -> Outcome {
    let can = Board::points().any(|at| state.board.is_legal(state.rule, state.turn, at));
    if can {
        return Outcome::unchanged(state);
    }
    finish(state, None, Reason::NoMoves)
}

fn finish(mut state: Gomoku, winner: Option<Side>, reason: Reason) -> Outcome {
    state.end = Some(End { winner, reason });
    Outcome::only_event(state, Event::Finished { winner, reason })
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 決着の後は、仕込みのほかを受け付けない
    #[rule(guard)]
    pub fn guard(state: &Gomoku, command: &Command) -> Option<Event> {
        match command {
            Command::Setup { .. } => None,
            Command::Start { .. } | Command::Place { .. } | Command::Resign => {
                state.end.map(|_| Event::Ignored {
                    reason: Ignore::GameOver,
                })
            }
        }
    }

    /// R-001 始める前に、禁じ手の設定を選ぶ(選ばなければ禁じ手なし)
    #[rule(command)]
    pub fn start(mut state: Gomoku, rule: Rule) -> Outcome {
        if state.board != Board::default() {
            return ignored(state, Ignore::Started);
        }
        state.rule = rule;
        Outcome::only_event(state, Event::Started { rule })
    }

    /// R-010 置く
    #[rule(command)]
    pub fn place(mut state: Gomoku, at: Point) -> Outcome {
        if state.board.at(at).is_some() {
            return ignored(state, Ignore::Occupied);
        }
        let side = state.turn;
        if state.rule == Rule::Renju && side == Side::Black {
            if let Some(foul) = state.board.foul(at) {
                return ignored(state, foul.into());
            }
        }
        let points = state.board.winning(state.rule, side, at);
        state.board = state.board.placed(side, at);
        state.moves += 1;
        state.turn = side.other();
        let placed = Outcome::only_event(state, Event::Placed { side, at });
        if points.is_empty() {
            return placed.then(settle);
        }
        placed
            .then(|state| Outcome::only_event(state, Event::Lined { side, points }))
            .then(|state| finish(state, Some(side), Reason::Five))
    }

    /// R-020 投了
    #[rule(command)]
    pub fn resign(state: Gomoku) -> Outcome {
        let winner = state.turn.other();
        finish(state, Some(winner), Reason::Resign)
    }

    /// R-090 仕込み: 盤・禁じ手の設定・手番を置き換える
    #[rule(command, staging)]
    pub fn setup(_state: Gomoku, layout: Layout, rule: Rule, turn: Side) -> Outcome {
        let state = Gomoku {
            board: layout.0,
            rule,
            turn,
            moves: 0,
            end: None,
        };
        Outcome::only_event(state, Event::SetUp { rule, turn }).then(settle)
    }

    /// 時計は置いた石の数(ログの見出しになる)
    #[rule(clock)]
    pub fn clock(state: &Gomoku) -> Option<u64> {
        Some(u64::from(state.moves))
    }

    /// 進行の状態(SPEC 9 章)
    #[rule(status)]
    pub fn status(state: &Gomoku) -> omochabox::Status {
        use omochabox::Status;
        let Some(end) = state.end else {
            return Status::awaiting_from([state.turn.to_string()]);
        };
        let status = match end.winner {
            Some(side) => Status::finished(format!("{side}_win"))
                .ranked([[side.to_string()], [side.other().to_string()]]),
            None => Status::finished("draw").ranked([["black", "white"]]),
        };
        status
            .attr("moves", i64::from(state.moves))
            .attr("reason", end.reason.to_string())
    }
}

/// 役割は黒と白。隠れた情報はなく、どちらにも全部が見える。
impl omochabox::Visibility for rules::Rules {
    type Role = Side;

    fn roles(_state: &Gomoku) -> Vec<Side> {
        vec![Side::Black, Side::White]
    }

    fn event_scope(_event: &Event) -> omochabox::Scope<Side, Event> {
        omochabox::Scope::All
    }
}

/// 対戦相手(`bot.rs`)に渡す見え方。
impl omochabox::Observe for rules::Rules {
    type View = Gomoku;

    fn view(state: &Gomoku, _role: Option<&Side>) -> Gomoku {
        state.clone()
    }
}
