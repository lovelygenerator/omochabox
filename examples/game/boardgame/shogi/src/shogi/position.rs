//! 局面と合法手(SPEC 7 章)。

use std::fmt;

use omochabox_kit::Grid;

use super::piece::{Hands, Man, Move, Piece, Side, Square, AROUND};
use super::Ignore;

type Cells = Grid<Option<Man>, 9, 9>;

/// 局面。盤・持ち駒・手番。これが等しければ「同一局面」(対局規則 第8条1項)。
#[derive(Clone, PartialEq, Eq)]
pub struct Position {
    pub(super) cells: Cells,
    /// 持ち駒
    pub hands: Hands,
    /// 手番
    pub turn: Side,
}

impl Position {
    /// 空の盤。
    pub(super) fn empty(turn: Side) -> Position {
        Position {
            cells: Cells::filled(None),
            hands: Hands::default(),
            turn,
        }
    }

    /// 全部の升(1段目の左(9筋)から、読む順)。
    pub fn squares() -> impl Iterator<Item = Square> {
        Cells::cells()
    }

    /// その升の駒。
    pub fn at(&self, at: Square) -> Option<Man> {
        self.cells[at]
    }

    /// 駒の一覧(読む順)。
    pub fn men(&self) -> impl Iterator<Item = (Square, Man)> + '_ {
        Self::squares().filter_map(|at| Some((at, self.at(at)?)))
    }

    /// 玉の升。
    pub fn king(&self, side: Side) -> Option<Square> {
        self.men()
            .find(|(_, m)| m.side == side && m.piece == Piece::King)
            .map(|(at, _)| at)
    }

    /// K-01: `by` の駒が `at` に利いているか。
    ///
    /// 升から外へたどり、最初に当たった駒がこちらへ来られるかを見る。
    pub fn attacked(&self, at: Square, by: Side) -> bool {
        // 向きは `by` から見た値。駒はその逆にいる
        let knight = |right: i32| {
            at.offset(by, (right, -2))
                .and_then(|q| self.at(q))
                .is_some_and(|m| m.side == by && m.piece == Piece::Knight && !m.promoted)
        };
        let line = |dir: (i32, i32)| {
            let hit = (1..9)
                .map_while(|n| Some((n, at.offset(by, (-dir.0 * n, -dir.1 * n))?)))
                .find_map(|(n, q)| Some((n, self.at(q)?)));
            hit.is_some_and(|(n, m)| {
                let (steps, slides) = m.moves();
                m.side == by && (slides.contains(&dir) || n == 1 && steps.contains(&dir))
            })
        };
        AROUND.into_iter().any(line) || knight(1) || knight(-1)
    }

    /// その側の玉が取られる形か。
    pub fn in_check(&self, side: Side) -> bool {
        self.king(side)
            .is_some_and(|k| self.attacked(k, side.other()))
    }

    /// K-02: 駒の動きだけで行ける升(自分の玉が取られるかは見ない)。
    fn reach(&self, from: Square, man: Man) -> Vec<Square> {
        let open = |q: &Square| !self.at(*q).is_some_and(|m| m.side == man.side);
        let (steps, slides) = man.moves();
        let mut out: Vec<Square> = steps
            .iter()
            .filter_map(|&dir| from.offset(man.side, dir))
            .filter(open)
            .collect();
        for &(right, ahead) in slides {
            for q in (1..9).map_while(|n| from.offset(man.side, (right * n, ahead * n))) {
                out.extend(Some(q).filter(open));
                if self.at(q).is_some() {
                    break;
                }
            }
        }
        out
    }

    /// K-03: その動きで成れるか。
    pub(super) fn may_promote(man: Man, from: Square, to: Square) -> bool {
        man.piece.can_promote() && !man.promoted && (man.side.in_camp(from) || man.side.in_camp(to))
    }

    /// K-04: 成らずにそこへ置くと、二度と動けないか(行き所のない駒)。
    fn stuck(side: Side, piece: Piece, to: Square) -> bool {
        side.depth(to) <= piece.dead_ranks()
    }

    /// K-05: その筋に、成っていない自分の歩があるか(二歩)。
    fn has_pawn(&self, side: Side, file: i32) -> bool {
        let pawn = Man {
            side,
            piece: Piece::Pawn,
            promoted: false,
        };
        (1..=9)
            .filter_map(|rank| Square::new(file, rank))
            .any(|q| self.at(q) == Some(pawn))
    }

    /// K-06: 歩を打って詰ませる手か(打ち歩詰め)。ほかの条件は満たしていること。
    fn mates_with_pawn(&self, mv: Move) -> bool {
        let Move::Drop {
            piece: Piece::Pawn,
            to,
        } = mv
        else {
            return false;
        };
        // 王手になるのは、玉のすぐ前に打ったときだけ
        let head = to.offset(self.turn, (0, 1)).and_then(|q| self.at(q));
        let king = head.is_some_and(|m| m.piece == Piece::King && m.side != self.turn);
        // すぐ前の歩の王手は合駒で防げないので、応手に打ち歩詰めの判定は現れず、ここの再帰は1段で終わる
        king && self.apply(mv).0.legal_moves().is_empty()
    }

    /// 手が合法か。合法でなければ理由(SPEC 4 章の表の順に調べる)。
    pub fn judge(&self, mv: Move) -> Result<(), Ignore> {
        match mv {
            Move::Go { from, to, promote } => {
                let man = self.at(from).ok_or(Ignore::NoPiece)?;
                if man.side != self.turn {
                    return Err(Ignore::NotYourPiece);
                }
                if !self.reach(from, man).contains(&to) {
                    return Err(Ignore::Unreachable);
                }
                if promote && !Self::may_promote(man, from, to) {
                    return Err(Ignore::CannotPromote);
                }
                if !promote && !man.promoted && Self::stuck(man.side, man.piece, to) {
                    return Err(Ignore::DeadEnd);
                }
            }
            Move::Drop { piece, to } => {
                if self.hands.count(self.turn, piece) == 0 {
                    return Err(Ignore::NotInHand);
                }
                if self.at(to).is_some() {
                    return Err(Ignore::Occupied);
                }
                if Self::stuck(self.turn, piece, to) {
                    return Err(Ignore::DeadEnd);
                }
                if piece == Piece::Pawn && self.has_pawn(self.turn, to.file()) {
                    return Err(Ignore::TwoPawns);
                }
            }
        }
        if self.apply(mv).0.in_check(self.turn) {
            return Err(Ignore::KingInCheck);
        }
        if self.mates_with_pawn(mv) {
            return Err(Ignore::PawnDropMate);
        }
        Ok(())
    }

    /// 合法手の全部。盤の駒を動かす手、打つ手(持ち駒を書く順)の順。
    pub fn legal_moves(&self) -> Vec<Move> {
        let mut out = self.board_moves();
        self.drops(&mut out);
        out
    }

    /// 合法手のうち、盤の駒を動かす手(元の升の読む順。成る手が先)。
    pub fn board_moves(&self) -> Vec<Move> {
        let mut out = Vec::new();
        let side = self.turn;
        for (from, man) in self.men().filter(|(_, m)| m.side == side) {
            for to in self.reach(from, man) {
                let go = |promote| Move::Go { from, to, promote };
                // 玉が取られるかは、成るかどうかによらない
                if self.apply(go(false)).0.in_check(side) {
                    continue;
                }
                if Self::may_promote(man, from, to) {
                    out.push(go(true));
                }
                if man.promoted || !Self::stuck(side, man.piece, to) {
                    out.push(go(false));
                }
            }
        }
        out
    }

    fn drops(&self, out: &mut Vec<Move>) {
        let side = self.turn;
        let held: Vec<Piece> = self.hands.iter(side).map(|(p, _)| p).collect();
        let Some(&any) = held.first() else {
            return;
        };
        // 王手を防げるかは、打つ種類によらない。王手でなければ、打って自分の玉が取られることはない
        let check = self.in_check(side);
        let open: Vec<Square> = Self::squares()
            .filter(|&to| self.at(to).is_none())
            .filter(|&to| !check || !self.apply(Move::Drop { piece: any, to }).0.in_check(side))
            .collect();
        for piece in held {
            out.extend(
                open.iter()
                    .filter(|&&to| !Self::stuck(side, piece, to))
                    .filter(|to| piece != Piece::Pawn || !self.has_pawn(side, to.file()))
                    .map(|&to| Move::Drop { piece, to })
                    .filter(|&mv| !self.mates_with_pawn(mv)),
            );
        }
    }

    /// 手を当てた局面(合法かは見ない)と、取った駒。取った駒は成りを戻して持ち駒に加える。手番は相手に移る。
    pub fn apply(&self, mv: Move) -> (Position, Option<Man>) {
        let mut next = self.clone();
        let side = self.turn;
        next.turn = side.other();
        let captured = match mv {
            Move::Go { from, to, promote } => {
                let man = next.cells[from].take().map(|m| Man {
                    promoted: m.promoted || promote,
                    ..m
                });
                std::mem::replace(&mut next.cells[to], man)
            }
            Move::Drop { piece, to } => {
                next.hands.take(side, piece);
                next.cells[to] = Some(Man {
                    side,
                    piece,
                    promoted: false,
                });
                None
            }
        };
        if let Some(man) = captured {
            next.hands.add(side, man.piece, 1);
        }
        (next, captured)
    }

    /// K-07: 入玉宣言の点と、敵陣にある玉以外の駒の数。点は敵陣の駒と持ち駒を数える。
    pub fn camp(&self, side: Side) -> (u32, usize) {
        let inside: Vec<Piece> = self
            .men()
            .filter(|&(at, m)| m.side == side && side.in_camp(at) && m.piece != Piece::King)
            .map(|(_, m)| m.piece)
            .collect();
        let held = self.hands.iter(side);
        let points = inside.iter().map(|p| p.points()).sum::<u32>()
            + held.map(|(p, n)| p.points() * u32::from(n)).sum::<u32>();
        (points, inside.len())
    }
}

/// SFEN の先頭の3項目。jsonl と失敗の報告を読める長さにする。
impl fmt::Debug for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        super::notation::write_position(f, self)
    }
}
