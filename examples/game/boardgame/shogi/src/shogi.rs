//! 将棋の1局のルール(SPEC 3〜9 章)。合法手は `shogi/position.rs`。

pub mod notation;
pub mod piece;
pub mod position;

pub use notation::{kifu, mark, name, place, Sfen, START};
pub use piece::{Hands, Man, Move, Piece, Side, Square};
pub use position::Position;

/// 千日手になる、同一局面の回数(対局規則 第8条1項)。
pub const REPEATS: usize = 4;
/// 持将棋になる手数(対局規則 第9条6項)。
pub const MOVE_LIMIT: u16 = 500;
/// 入玉宣言で勝ちになる点(対局規則 第9条5項)。
pub const WIN_POINTS: u32 = 31;
/// 入玉宣言で引き分けになる点(対局規則 第9条5項)。
pub const DRAW_POINTS: u32 = 24;
/// 入玉宣言に要る、敵陣の駒の数(玉を除く。対局規則 第9条5項)。
pub const CAMP_MEN: usize = 10;

/// 受け付けなかった理由(SPEC 4 章)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Ignore {
    /// 元の升に駒がない
    NoPiece,
    /// 相手の駒
    NotYourPiece,
    /// その駒はそこへ動けない
    Unreachable,
    /// 成れない
    CannotPromote,
    /// 行き所のない駒になる
    DeadEnd,
    /// 持ち駒にない
    NotInHand,
    /// 打つ升に駒がある
    Occupied,
    /// 二歩
    TwoPawns,
    /// 打ち歩詰め
    PawnDropMate,
    /// 自分の玉が取られる
    KingInCheck,
    /// 宣言: 玉が敵陣にいない
    KingOutside,
    /// 宣言: 敵陣の駒が足りない
    TooFewMen,
    /// 宣言: 点が足りない
    TooFewPoints,
    /// 決着した後
    GameOver,
}

/// 決着の理由。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Reason {
    /// 詰み
    Checkmate,
    /// 王手ではないが、指せる手がない
    NoMoves,
    /// 投了
    Resign,
    /// 千日手
    Repetition,
    /// 連続王手の千日手
    PerpetualCheck,
    /// 入玉宣言(勝ち)
    Declaration,
    /// 入玉宣言(点が足りず引き分け)
    Impasse,
    /// 手数の上限
    MoveLimit,
}

/// 決着の中身。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct End {
    /// 勝者(引き分けは `None`)
    pub winner: Option<Side>,
    /// 理由
    pub reason: Reason,
}

/// 現れた局面。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// 局面
    pub position: Position,
    /// 手番の側の玉に王手がかかっているか(直前の手が王手だったか)
    pub check: bool,
}

/// 状態全体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shogi {
    /// 今の局面
    pub position: Position,
    /// 次が何手目か
    pub number: u16,
    /// 直前の手の先の升(棋譜の「同」に使う)
    pub last: Option<Square>,
    /// 始めからの全部の局面(最後が今の局面)。取った駒を打てるので、取った後でも前の局面に戻りうる
    pub history: Vec<Seen>,
    /// 決着(まだなら `None`)
    pub end: Option<End>,
}

impl From<Sfen> for Shogi {
    fn from(Sfen { position, number }: Sfen) -> Self {
        let mut state = Shogi {
            position,
            number,
            last: None,
            history: Vec::new(),
            end: None,
        };
        state.remember();
        state
    }
}

impl Default for Shogi {
    fn default() -> Self {
        START
            .parse::<Sfen>()
            .expect("the starting position is a valid SFEN")
            .into()
    }
}

impl Shogi {
    /// 今の局面の SFEN。
    pub fn sfen(&self) -> Sfen {
        Sfen {
            position: self.position.clone(),
            number: self.number,
        }
    }

    fn remember(&mut self) {
        self.history.push(Seen {
            check: self.position.in_check(self.position.turn),
            position: self.position.clone(),
        });
    }

    /// 今の局面が王手か。
    pub fn in_check(&self) -> bool {
        self.history.last().is_some_and(|s| s.check)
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
        let now = &self.position;
        self.history.iter().filter(|s| s.position == *now).count()
    }

    /// K-08: 同一局面が最初に現れてから今までの手が、全部王手だった側。
    ///
    /// 両方とも全部王手なら `None`(規則に定めがない。U-04)。
    pub fn perpetual_checker(&self) -> Option<Side> {
        let now = &self.position;
        let first = self.history.iter().position(|s| s.position == *now)?;
        let since = self.history.get(first + 1..).filter(|s| !s.is_empty())?;
        // `side` が指した後の局面は、相手の番になっている
        let always = |side: Side| {
            let mut after = since.iter().filter(|s| s.position.turn != side);
            after.all(|s| s.check)
        };
        match Side::BOTH.map(always) {
            [true, false] => Some(Side::Sente),
            [false, true] => Some(Side::Gote),
            _ => None,
        }
    }

    /// K-07: 手番の側が今宣言したときの結果。できなければ理由。
    pub fn declaration(&self) -> Result<End, Ignore> {
        let side = self.position.turn;
        if !self.position.king(side).is_some_and(|k| side.in_camp(k)) {
            return Err(Ignore::KingOutside);
        }
        if self.in_check() {
            return Err(Ignore::KingInCheck);
        }
        match self.position.camp(side) {
            (_, men) if men < CAMP_MEN => Err(Ignore::TooFewMen),
            (WIN_POINTS.., _) => Ok(End {
                winner: Some(side),
                reason: Reason::Declaration,
            }),
            (DRAW_POINTS.., _) => Ok(End {
                winner: None,
                reason: Reason::Impasse,
            }),
            _ => Err(Ignore::TooFewPoints),
        }
    }

    /// K-09: 手数の上限に達したか。上限のときに王手が続いていれば、途切れるまで待つ。
    fn out_of_moves(&self) -> bool {
        let played = self.number - 1;
        // 直前の手が王手を受けた手なら、王手をかけている側がまだ続けるかもしれない
        let evaded = self.history.iter().rev().nth(1).is_some_and(|s| s.check);
        played >= MOVE_LIMIT && !self.in_check() && (played == MOVE_LIMIT || !evaded)
    }
}

/// 出来事(SPEC 6 章)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// 盤の駒を動かした
    Moved {
        /// 何手目か
        number: u16,
        /// 動いた駒(成る前)
        man: Man,
        /// 手
        mv: Move,
        /// 棋譜の表記
        kifu: String,
    },
    /// 持ち駒を打った
    Dropped {
        /// 何手目か
        number: u16,
        /// 打った駒
        man: Man,
        /// 手
        mv: Move,
        /// 棋譜の表記
        kifu: String,
    },
    /// 駒を取り、成りを戻して持ち駒に加えた
    Captured {
        /// 取られた駒(取られたときの姿)
        man: Man,
        /// 升
        at: Square,
    },
    /// 成った
    Promoted {
        /// 成った駒(成った後)
        man: Man,
        /// 升
        at: Square,
    },
    /// 王手がかかった(詰みのときは出さない)
    Checked {
        /// かけられた側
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
        sfen: Box<Sfen>,
    },
    /// 受け付けなかった
    Ignored {
        /// 理由
        reason: Ignore,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Shogi, Event>;

fn ignored(state: Shogi, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { reason })
}

fn finish(mut state: Shogi, end: End) -> Outcome {
    let End { winner, reason } = end;
    state.end = Some(end);
    Outcome::only_event(state, Event::Finished { winner, reason })
}

/// R-020 手の後の判定。上から順に、最初に当てはまったもので決着する。
fn settle(state: Shogi) -> Outcome {
    let side = state.position.turn;
    let check = state.in_check();
    if state.position.legal_moves().is_empty() {
        let reason = if check {
            Reason::Checkmate
        } else {
            Reason::NoMoves
        };
        let winner = Some(side.other());
        return finish(state, End { winner, reason });
    }
    let end = if state.repeats() >= REPEATS {
        Some(match state.perpetual_checker() {
            Some(checker) => End {
                winner: Some(checker.other()),
                reason: Reason::PerpetualCheck,
            },
            None => End {
                winner: None,
                reason: Reason::Repetition,
            },
        })
    } else if state.out_of_moves() {
        Some(End {
            winner: None,
            reason: Reason::MoveLimit,
        })
    } else {
        None
    };
    let out = if check {
        Outcome::only_event(state, Event::Checked { side })
    } else {
        Outcome::unchanged(state)
    };
    match end {
        Some(end) => out.then(|s| finish(s, end)),
        None => out,
    }
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 決着の後は、仕込みのほかを受け付けない
    #[rule(guard)]
    pub fn guard(state: &Shogi, command: &Command) -> Option<Event> {
        match command {
            Command::Setup { .. } => None,
            Command::Move { .. } | Command::Declare | Command::Resign => {
                state.end.map(|_| Event::Ignored {
                    reason: Ignore::GameOver,
                })
            }
        }
    }

    /// R-010 指す(盤の駒を動かす・持ち駒を打つ)
    #[rule(command, name = "move")]
    pub fn make_move(mut state: Shogi, mv: Move) -> Outcome {
        if let Err(reason) = state.position.judge(mv) {
            return ignored(state, reason);
        }
        let number = state.number;
        let kifu = kifu(&state.position, mv, state.last);
        let to = mv.to();
        let mut events = Vec::new();
        let (next, captured) = state.position.apply(mv);
        match mv {
            Move::Go { from, promote, .. } => {
                let Some(man) = state.position.at(from) else {
                    return ignored(state, Ignore::NoPiece);
                };
                events.push(Event::Moved {
                    number,
                    man,
                    mv,
                    kifu,
                });
                events.extend(captured.map(|man| Event::Captured { man, at: to }));
                if promote {
                    let man = Man {
                        promoted: true,
                        ..man
                    };
                    events.push(Event::Promoted { man, at: to });
                }
            }
            Move::Drop { piece, .. } => events.push(Event::Dropped {
                number,
                man: Man {
                    side: state.position.turn,
                    piece,
                    promoted: false,
                },
                mv,
                kifu,
            }),
        }
        state.position = next;
        state.number += 1;
        state.last = Some(to);
        state.remember();
        Outcome { state, events }.then(settle)
    }

    /// R-030 入玉宣言
    #[rule(command)]
    pub fn declare(state: Shogi) -> Outcome {
        match state.declaration() {
            Ok(end) => finish(state, end),
            Err(reason) => ignored(state, reason),
        }
    }

    /// R-031 投了
    #[rule(command)]
    pub fn resign(state: Shogi) -> Outcome {
        let end = End {
            winner: Some(state.position.turn.other()),
            reason: Reason::Resign,
        };
        finish(state, end)
    }

    /// R-090 仕込み: 局面を置き換える
    #[rule(command, staging)]
    pub fn setup(_state: Shogi, sfen: Sfen) -> Outcome {
        Outcome::only_event(sfen.clone().into(), Event::SetUp { sfen: sfen.into() }).then(settle)
    }

    /// 時計は、両者が指した手の数(ログの見出しになる)
    #[rule(clock)]
    pub fn clock(state: &Shogi) -> Option<u64> {
        Some(u64::from(state.number) - 1)
    }

    /// 進行の状態(SPEC 9 章)
    #[rule(status)]
    pub fn status(state: &Shogi) -> omochabox::Status {
        use omochabox::Status;
        let Some(end) = state.end else {
            return Status::awaiting_from([state.position.turn.to_string()]);
        };
        let status = match end.winner {
            Some(side) => Status::finished(format!("{side}_win"))
                .ranked([[side.to_string()], [side.other().to_string()]]),
            None => Status::finished("draw").ranked([["sente", "gote"]]),
        };
        status
            .attr("reason", end.reason.to_string())
            .attr("plies", i64::from(state.number) - 1)
    }
}

/// 役割は先手と後手。隠れた情報はなく、どちらにも全部が見える。
impl omochabox::Visibility for rules::Rules {
    type Role = Side;

    fn roles(_state: &Shogi) -> Vec<Side> {
        Side::BOTH.to_vec()
    }

    fn event_scope(_event: &Event) -> omochabox::Scope<Side, Event> {
        omochabox::Scope::All
    }
}

/// 対戦相手(`bot.rs`)に渡す見え方。
impl omochabox::Observe for rules::Rules {
    type View = Shogi;

    fn view(state: &Shogi, _role: Option<&Side>) -> Shogi {
        state.clone()
    }
}
