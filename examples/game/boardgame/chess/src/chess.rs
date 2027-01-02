//! チェスの1局のルール(SPEC 3〜9 章)。合法手は `chess/position.rs`。

pub mod notation;
pub mod piece;
pub mod position;

pub use notation::{san, Fen, START};
pub use piece::{Castling, Man, Move, Piece, Side, Square, Wing};
pub use position::{Effect, Position};

/// 請求で引き分けにできる、同じ局面の回数(FIDE 9.2)。
pub const CLAIM_REPEATS: usize = 3;
/// 自動で引き分けになる、同じ局面の回数(FIDE 9.6.1)。
pub const AUTO_REPEATS: usize = 5;
/// 請求で引き分けにできる、静かな手の数(両者 50 手ずつ。FIDE 9.3)。
pub const CLAIM_QUIET: u16 = 100;
/// 自動で引き分けになる、静かな手の数(両者 75 手ずつ。FIDE 9.6.2)。
pub const AUTO_QUIET: u16 = 150;

/// 受け付けなかった理由(SPEC 4 章)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Ignore {
    /// 元の升に駒がない
    NoPiece,
    /// 相手の駒
    NotYourPiece,
    /// その駒はそこへ動けない
    Unreachable,
    /// キャスリングの権利がない
    CastlingLost,
    /// 王とルークの間に駒がある
    CastlingBlocked,
    /// 王のいる升・通る升・先の升に利きがある
    CastlingAttacked,
    /// 昇格する種類を書いていない
    PromotionNeeded,
    /// 昇格しない手に種類を書いた
    PromotionNotAllowed,
    /// 自分の王が取られる
    KingInCheck,
    /// 引き分けの提案がもう出ている
    OfferPending,
    /// 相手の提案がない
    NoOffer,
    /// 引き分けを請求できる条件を満たしていない
    NothingToClaim,
    /// 決着した後
    GameOver,
}

/// 決着の理由。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Reason {
    /// チェックメイト
    Checkmate,
    /// 投了
    Resign,
    /// ステイルメイト
    Stalemate,
    /// 駒が足りない
    DeadPosition,
    /// 同じ局面が3回(請求)
    Threefold,
    /// 同じ局面が5回(自動)
    Fivefold,
    /// 静かな手が 50 手ずつ(請求)
    FiftyMoves,
    /// 静かな手が 75 手ずつ(自動)
    SeventyFiveMoves,
    /// 合意
    Agreement,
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
pub struct Chess {
    /// 今の局面
    pub position: Position,
    /// 静かな手(ポーンの動きも取りもない手)が続いた数
    pub quiet: u16,
    /// 何手目か(黒が指すと増える)
    pub number: u16,
    /// 最後にポーンが動くか駒が取られてからの局面(最後が今の局面)。それより前の局面には戻れない
    pub history: Vec<Position>,
    /// 引き分けを提案した側
    pub offer: Option<Side>,
    /// 決着(まだなら `None`)
    pub end: Option<End>,
}

impl From<Fen> for Chess {
    fn from(fen: Fen) -> Self {
        Chess {
            history: vec![fen.position.clone()],
            position: fen.position,
            quiet: fen.quiet,
            number: fen.number,
            offer: None,
            end: None,
        }
    }
}

impl Default for Chess {
    fn default() -> Self {
        START
            .parse::<Fen>()
            .expect("the starting position is a valid FEN")
            .into()
    }
}

impl Chess {
    /// 今の局面の FEN。
    pub fn fen(&self) -> Fen {
        Fen {
            position: self.position.clone(),
            quiet: self.quiet,
            number: self.number,
        }
    }

    /// 手番の側の合法手。決着の後は空。
    pub fn legal_moves(&self) -> Vec<Move> {
        match self.end {
            None => self.position.legal_moves(),
            Some(_) => Vec::new(),
        }
    }

    /// 今と同じ局面が現れた回数(今を含む)。
    pub fn repeats(&self) -> usize {
        self.history.iter().filter(|p| **p == self.position).count()
    }

    /// 今の局面で請求できる引き分け。
    pub fn claimable(&self) -> Option<Reason> {
        if self.repeats() >= CLAIM_REPEATS {
            Some(Reason::Threefold)
        } else if self.quiet >= CLAIM_QUIET {
            Some(Reason::FiftyMoves)
        } else {
            None
        }
    }
}

/// 出来事(SPEC 6 章)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// 指した
    Moved {
        /// 何手目か
        number: u16,
        /// 指した側
        side: Side,
        /// 動いた駒(昇格の前の種類)
        piece: Piece,
        /// 手
        mv: Move,
        /// 棋譜の表記(SAN)
        san: String,
    },
    /// 駒を取った
    Captured {
        /// 取られた側
        side: Side,
        /// 取られた駒
        piece: Piece,
        /// 取られた駒のいた升
        at: Square,
        /// アンパッサンか
        en_passant: bool,
    },
    /// キャスリングで、ルークも動いた
    Castled {
        /// 指した側
        side: Side,
        /// どちら側か
        wing: Wing,
    },
    /// ポーンが昇格した
    Promoted {
        /// 指した側
        side: Side,
        /// 昇格した種類
        piece: Piece,
        /// 升
        at: Square,
    },
    /// 王に利きがかかった(詰みのときは出さない)
    Checked {
        /// かけられた側
        side: Side,
    },
    /// 引き分けを提案した
    DrawOffered {
        /// 提案した側
        side: Side,
    },
    /// 提案に応じずに指した
    DrawDeclined {
        /// 応じなかった側
        side: Side,
    },
    /// 決着した
    Finished {
        /// 勝者(引き分けは `None`)
        winner: Option<Side>,
        /// 理由
        reason: Reason,
    },
    /// 局面を仕込んだ
    SetUp {
        /// 局面
        fen: Fen,
    },
    /// 受け付けなかった
    Ignored {
        /// 理由
        reason: Ignore,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Chess, Event>;

fn ignored(state: Chess, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { reason })
}

fn finish(mut state: Chess, winner: Option<Side>, reason: Reason) -> Outcome {
    state.end = Some(End { winner, reason });
    Outcome::only_event(state, Event::Finished { winner, reason })
}

/// R-020 手の後の判定。上から順に、最初に当てはまったもので決着する。
fn settle(state: Chess) -> Outcome {
    let side = state.position.turn;
    let check = state.position.in_check(side);
    if state.position.legal_moves().is_empty() {
        return if check {
            finish(state, Some(side.other()), Reason::Checkmate)
        } else {
            finish(state, None, Reason::Stalemate)
        };
    }
    let draw = if state.position.is_dead() {
        Some(Reason::DeadPosition)
    } else if state.repeats() >= AUTO_REPEATS {
        Some(Reason::Fivefold)
    } else if state.quiet >= AUTO_QUIET {
        Some(Reason::SeventyFiveMoves)
    } else {
        None
    };
    let out = if check {
        Outcome::only_event(state, Event::Checked { side })
    } else {
        Outcome::unchanged(state)
    };
    match draw {
        Some(reason) => out.then(|s| finish(s, None, reason)),
        None => out,
    }
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 決着の後は、仕込みのほかを受け付けない
    #[rule(guard)]
    pub fn guard(state: &Chess, command: &Command) -> Option<Event> {
        match command {
            Command::Setup { .. } => None,
            Command::Move { .. }
            | Command::OfferDraw
            | Command::AcceptDraw
            | Command::ClaimDraw
            | Command::Resign => state.end.map(|_| Event::Ignored {
                reason: Ignore::GameOver,
            }),
        }
    }

    /// R-010 指す
    #[rule(command, name = "move")]
    pub fn make_move(mut state: Chess, mv: Move) -> Outcome {
        if let Err(reason) = state.position.judge(mv) {
            return ignored(state, reason);
        }
        let side = state.position.turn;
        let Some(Man { piece, .. }) = state.position.at(mv.from) else {
            return ignored(state, Ignore::NoPiece);
        };
        let (next, effect) = state.position.apply(mv);
        let mut events = Vec::new();
        // 相手の提案には、指すことで断る(R-030)
        if state.offer == Some(side.other()) {
            state.offer = None;
            events.push(Event::DrawDeclined { side });
        }
        events.push(Event::Moved {
            number: state.number,
            side,
            piece,
            mv,
            san: san(&state.position, mv),
        });
        if let Some((man, at)) = effect.captured {
            events.push(Event::Captured {
                side: man.side,
                piece: man.piece,
                at,
                en_passant: at != mv.to,
            });
        }
        if let Some(wing) = effect.castled {
            events.push(Event::Castled { side, wing });
        }
        if let Some(piece) = mv.promotion {
            events.push(Event::Promoted {
                side,
                piece,
                at: mv.to,
            });
        }
        if effect.pawn || effect.captured.is_some() {
            state.quiet = 0;
            state.history.clear();
        } else {
            state.quiet += 1;
        }
        if side == Side::Black {
            state.number += 1;
        }
        state.history.push(next.clone());
        state.position = next;
        Outcome { state, events }.then(settle)
    }

    /// R-030 引き分けを提案する(手番のうちに出し、そのまま指す。相手は自分の番で応じるか指すかを選ぶ)
    #[rule(command)]
    pub fn offer_draw(mut state: Chess) -> Outcome {
        if state.offer.is_some() {
            return ignored(state, Ignore::OfferPending);
        }
        let side = state.position.turn;
        state.offer = Some(side);
        Outcome::only_event(state, Event::DrawOffered { side })
    }

    /// R-031 相手の提案に応じる
    #[rule(command)]
    pub fn accept_draw(state: Chess) -> Outcome {
        if state.offer != Some(state.position.turn.other()) {
            return ignored(state, Ignore::NoOffer);
        }
        finish(state, None, Reason::Agreement)
    }

    /// R-032 引き分けを請求する
    #[rule(command)]
    pub fn claim_draw(state: Chess) -> Outcome {
        match state.claimable() {
            Some(reason) => finish(state, None, reason),
            None => ignored(state, Ignore::NothingToClaim),
        }
    }

    /// R-033 投了
    #[rule(command)]
    pub fn resign(state: Chess) -> Outcome {
        let winner = state.position.turn.other();
        finish(state, Some(winner), Reason::Resign)
    }

    /// R-090 仕込み: 局面を置き換える
    #[rule(command, staging)]
    pub fn setup(_state: Chess, fen: Fen) -> Outcome {
        Outcome::only_event(fen.clone().into(), Event::SetUp { fen }).then(settle)
    }

    /// 時計は、始めの局面から両者が指した手の数(ログの見出しになる)
    #[rule(clock)]
    pub fn clock(state: &Chess) -> Option<u64> {
        let black = u64::from(state.position.turn == Side::Black);
        Some((u64::from(state.number) - 1) * 2 + black)
    }

    /// 進行の状態(SPEC 9 章)
    #[rule(status)]
    pub fn status(state: &Chess) -> omochabox::Status {
        use omochabox::Status;
        let Some(end) = state.end else {
            return Status::awaiting_from([state.position.turn.to_string()]);
        };
        let status = match end.winner {
            Some(side) => Status::finished(format!("{side}_win"))
                .ranked([[side.to_string()], [side.other().to_string()]]),
            None => Status::finished("draw").ranked([["white", "black"]]),
        };
        status.attr("reason", end.reason.to_string()).attr(
            "plies",
            clock(state).map_or(0, |n| i64::try_from(n).unwrap_or(i64::MAX)),
        )
    }
}

/// 役割は白と黒。隠れた情報はなく、どちらにも全部が見える。
impl omochabox::Visibility for rules::Rules {
    type Role = Side;

    fn roles(_state: &Chess) -> Vec<Side> {
        Side::BOTH.to_vec()
    }

    fn event_scope(_event: &Event) -> omochabox::Scope<Side, Event> {
        omochabox::Scope::All
    }
}

/// 対戦相手(`bot.rs`)に渡す見え方。
impl omochabox::Observe for rules::Rules {
    type View = Chess;

    fn view(state: &Chess, _role: Option<&Side>) -> Chess {
        state.clone()
    }
}
