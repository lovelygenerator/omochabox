//! リバーシのルール(SPEC 3〜9 章)。盤と返す石は `reversi/board.rs`。

pub mod board;

pub use board::{Board, Layout, Side, Square};

/// 受け付けなかった理由(SPEC 4 章)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Ignore {
    /// その升にはもう石がある
    Occupied,
    /// 1個も挟めない
    NothingToFlip,
    /// 決着した後
    GameOver,
}

/// 決着の理由。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Reason {
    /// どちらも置けない
    NoMoves,
    /// 投了
    Resign,
}

/// 決着の中身。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct End {
    /// 勝者(同じ数なら `None`)
    pub winner: Option<Side>,
    /// 理由
    pub reason: Reason,
}

/// 状態全体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reversi {
    /// 盤
    pub board: Board,
    /// 手番
    pub turn: Side,
    /// 置いた石の数
    pub moves: u8,
    /// 決着(まだなら `None`)
    pub end: Option<End>,
}

impl Default for Reversi {
    fn default() -> Self {
        Reversi {
            board: Board::default(),
            turn: Side::Black,
            moves: 0,
            end: None,
        }
    }
}

impl Reversi {
    /// 手番の側の合法手(読む順)。決着の後は空。
    pub fn legal_moves(&self) -> Vec<Square> {
        match self.end {
            None => self.board.moves(self.turn),
            Some(_) => Vec::new(),
        }
    }
}

/// 出来事(SPEC 6 章)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// 置いた
    Placed {
        /// 置いた側
        side: Side,
        /// 升
        at: Square,
    },
    /// 挟んだ石を返した
    Flipped {
        /// 返した側(石はこの色になる)
        side: Side,
        /// 返った升
        squares: Vec<Square>,
    },
    /// 置ける升がないので番を飛ばした
    Passed {
        /// 飛ばされた側
        side: Side,
    },
    /// 決着した
    Finished {
        /// 勝者(引き分けは `None`)
        winner: Option<Side>,
        /// 理由
        reason: Reason,
        /// 黒の石の数
        black: u8,
        /// 白の石の数
        white: u8,
    },
    /// 盤を仕込んだ
    SetUp {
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
pub type Outcome = omochabox::Outcome<Reversi, Event>;

fn ignored(state: Reversi, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { reason })
}

/// R-011 手番を決める。手番の側が置けなければパス、どちらも置けなければ終局(R-012)。
fn settle(mut state: Reversi) -> Outcome {
    let side = state.turn;
    if state.board.can_move(side) {
        return Outcome::unchanged(state);
    }
    if state.board.can_move(side.other()) {
        state.turn = side.other();
        return Outcome::only_event(state, Event::Passed { side });
    }
    let (black, white) = (
        state.board.count(Side::Black),
        state.board.count(Side::White),
    );
    let winner = match black.cmp(&white) {
        std::cmp::Ordering::Greater => Some(Side::Black),
        std::cmp::Ordering::Less => Some(Side::White),
        std::cmp::Ordering::Equal => None,
    };
    finish(state, winner, Reason::NoMoves)
}

fn finish(mut state: Reversi, winner: Option<Side>, reason: Reason) -> Outcome {
    state.end = Some(End { winner, reason });
    let (black, white) = (
        state.board.count(Side::Black),
        state.board.count(Side::White),
    );
    Outcome::only_event(
        state,
        Event::Finished {
            winner,
            reason,
            black,
            white,
        },
    )
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 決着の後は、仕込みのほかを受け付けない
    #[rule(guard)]
    pub fn guard(state: &Reversi, command: &Command) -> Option<Event> {
        match command {
            Command::Setup { .. } => None,
            Command::Place { .. } | Command::Resign => state.end.map(|_| Event::Ignored {
                reason: Ignore::GameOver,
            }),
        }
    }

    /// R-010 置く
    #[rule(command)]
    pub fn place(mut state: Reversi, at: Square) -> Outcome {
        if state.board.at(at).is_some() {
            return ignored(state, Ignore::Occupied);
        }
        let side = state.turn;
        let squares = state.board.flips(side, at);
        if squares.is_empty() {
            return ignored(state, Ignore::NothingToFlip);
        }
        state.board = state.board.placed(side, at, &squares);
        state.moves += 1;
        state.turn = side.other();
        Outcome {
            state,
            events: vec![Event::Placed { side, at }, Event::Flipped { side, squares }],
        }
        .then(settle)
    }

    /// R-020 投了
    #[rule(command)]
    pub fn resign(state: Reversi) -> Outcome {
        let winner = state.turn.other();
        finish(state, Some(winner), Reason::Resign)
    }

    /// R-090 仕込み: 盤と手番を置き換える
    #[rule(command, staging)]
    pub fn setup(_state: Reversi, layout: Layout, turn: Side) -> Outcome {
        let state = Reversi {
            board: layout.0,
            turn,
            moves: 0,
            end: None,
        };
        Outcome::only_event(state, Event::SetUp { turn }).then(settle)
    }

    /// 時計は置いた石の数(ログの見出しになる)
    #[rule(clock)]
    pub fn clock(state: &Reversi) -> Option<u64> {
        Some(u64::from(state.moves))
    }

    /// 進行の状態(SPEC 9 章)
    #[rule(status)]
    pub fn status(state: &Reversi) -> omochabox::Status {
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
            .attr("black", i64::from(state.board.count(Side::Black)))
            .attr("white", i64::from(state.board.count(Side::White)))
            .attr("reason", end.reason.to_string())
    }
}

/// 役割は黒と白。隠れた情報はなく、どちらにも全部が見える。
impl omochabox::Visibility for rules::Rules {
    type Role = Side;

    fn roles(_state: &Reversi) -> Vec<Side> {
        vec![Side::Black, Side::White]
    }

    fn event_scope(_event: &Event) -> omochabox::Scope<Side, Event> {
        omochabox::Scope::All
    }
}

/// 対戦相手(`bot.rs`)に渡す見え方。
impl omochabox::Observe for rules::Rules {
    type View = Reversi;

    fn view(state: &Reversi, _role: Option<&Side>) -> Reversi {
        state.clone()
    }
}
