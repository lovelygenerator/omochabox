//! 局面と合法手(SPEC 7 章)。

use std::fmt;

use omochabox_kit::Grid;

use super::piece::{Castling, Man, Move, Piece, Side, Square, Wing};
use super::Ignore;

const KNIGHT: [(i32, i32); 8] = [
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
];
const STRAIGHT: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];
const DIAGONAL: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, -1), (-1, 1)];

type Cells = Grid<Option<Man>, 8, 8>;

/// 局面。これが等しければ「同じ局面」(FIDE 9.2.3)。
///
/// アンパッサンの升は、実際に取れるときだけ持つ。取れない升を持つと、同じ局面を別の局面と数えてしまう。
#[derive(Clone, PartialEq, Eq)]
pub struct Position {
    pub(super) cells: Cells,
    /// 手番
    pub turn: Side,
    /// キャスリングの権利
    pub castling: Castling,
    /// アンパッサンで取れる升(飛び越された升)
    pub en_passant: Option<Square>,
}

/// 1手で起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Effect {
    /// 取った駒と、その升(アンパッサンでは先の升と違う)
    pub captured: Option<(Man, Square)>,
    /// キャスリングの側
    pub castled: Option<Wing>,
    /// ポーンが動いたか
    pub pawn: bool,
}

impl Position {
    /// 空の盤。
    pub(super) fn empty(turn: Side) -> Position {
        Position {
            cells: Cells::filled(None),
            turn,
            castling: Castling::default(),
            en_passant: None,
        }
    }

    /// 全部の升(8段目の左から、読む順)。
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

    /// 王の升。
    pub fn king(&self, side: Side) -> Option<Square> {
        let king = Man {
            side,
            piece: Piece::King,
        };
        self.men().find(|&(_, m)| m == king).map(|(at, _)| at)
    }

    /// K-01: `by` の駒が `at` に利いているか。
    pub fn attacked(&self, at: Square, by: Side) -> bool {
        let is = |q: Option<Square>, pieces: &[Piece]| {
            q.and_then(|q| self.at(q))
                .is_some_and(|m| m.side == by && pieces.contains(&m.piece))
        };
        let ray = |dirs: [(i32, i32); 4], pieces: &[Piece]| {
            dirs.into_iter().any(|(df, dr)| {
                let hit = (1..8)
                    .map_while(|n| at.offset(df * n, dr * n))
                    .find(|&q| self.at(q).is_some());
                is(hit, pieces)
            })
        };
        let back = -by.forward();
        [-1, 1]
            .into_iter()
            .any(|df| is(at.offset(df, back), &[Piece::Pawn]))
            || KNIGHT
                .into_iter()
                .any(|(df, dr)| is(at.offset(df, dr), &[Piece::Knight]))
            || STRAIGHT
                .into_iter()
                .chain(DIAGONAL)
                .any(|(df, dr)| is(at.offset(df, dr), &[Piece::King]))
            || ray(STRAIGHT, &[Piece::Rook, Piece::Queen])
            || ray(DIAGONAL, &[Piece::Bishop, Piece::Queen])
    }

    /// その側の王に利きがあるか。
    pub fn in_check(&self, side: Side) -> bool {
        self.king(side)
            .is_some_and(|k| self.attacked(k, side.other()))
    }

    /// K-02: 駒の動きだけで行ける升(自分の王が取られるかは見ない。キャスリングは含まない)。
    fn reach(&self, from: Square, man: Man) -> Vec<Square> {
        let mut out = Vec::new();
        let enemy = |q: Square| self.at(q).is_some_and(|m| m.side != man.side);
        let open = |q: Square| !self.at(q).is_some_and(|m| m.side == man.side);
        let step = |out: &mut Vec<Square>, dirs: &[(i32, i32)]| {
            out.extend(
                dirs.iter()
                    .filter_map(|&(df, dr)| from.offset(df, dr))
                    .filter(|&q| open(q)),
            );
        };
        let slide = |out: &mut Vec<Square>, dirs: &[(i32, i32)]| {
            for &(df, dr) in dirs {
                for q in (1..8).map_while(|n| from.offset(df * n, dr * n)) {
                    if open(q) {
                        out.push(q);
                    }
                    if self.at(q).is_some() {
                        break;
                    }
                }
            }
        };
        match man.piece {
            Piece::Knight => step(&mut out, &KNIGHT),
            Piece::King => {
                step(&mut out, &STRAIGHT);
                step(&mut out, &DIAGONAL);
            }
            Piece::Rook => slide(&mut out, &STRAIGHT),
            Piece::Bishop => slide(&mut out, &DIAGONAL),
            Piece::Queen => {
                slide(&mut out, &STRAIGHT);
                slide(&mut out, &DIAGONAL);
            }
            Piece::Pawn => {
                let up = man.side.forward();
                let empty = |q: &Square| self.at(*q).is_none();
                if let Some(one) = from.offset(0, up).filter(empty) {
                    out.push(one);
                    if from.rank() == man.side.home_rank() + up {
                        out.extend(from.offset(0, 2 * up).filter(empty));
                    }
                }
                out.extend(
                    [-1, 1]
                        .into_iter()
                        .filter_map(|df| from.offset(df, up))
                        .filter(|&q| enemy(q) || self.en_passant == Some(q)),
                );
            }
        }
        out
    }

    /// 王の2升の動きをキャスリングとして読む。王が元の升にいないか、2升の動きでなければ `None`。
    fn as_castling(&self, mv: Move) -> Option<Wing> {
        let man = self.at(mv.from)?;
        let home = Square::new(4, man.side.home_rank())?;
        if man.piece != Piece::King || mv.from != home || mv.to.rank() != home.rank() {
            return None;
        }
        Wing::BOTH.into_iter().find(|w| mv.to.file() == w.files().1)
    }

    /// K-03: キャスリングできるか。できなければ理由。
    fn check_castling(&self, wing: Wing) -> Result<(), Ignore> {
        let side = self.turn;
        if !self.castling.has(side, wing) {
            return Err(Ignore::CastlingLost);
        }
        let (rook, king_to, _) = wing.files();
        let rank = side.home_rank();
        let squares =
            |a: i32, b: i32| (a.min(b)..=a.max(b)).filter_map(move |f| Square::new(f, rank));
        if squares(rook, 4).any(|q| q.file() != rook && q.file() != 4 && self.at(q).is_some()) {
            return Err(Ignore::CastlingBlocked);
        }
        if squares(4, king_to).any(|q| self.attacked(q, side.other())) {
            return Err(Ignore::CastlingAttacked);
        }
        Ok(())
    }

    /// 手が合法か。合法でなければ理由(SPEC 4 章の表の順に調べる)。
    pub fn judge(&self, mv: Move) -> Result<(), Ignore> {
        let man = self.at(mv.from).ok_or(Ignore::NoPiece)?;
        if man.side != self.turn {
            return Err(Ignore::NotYourPiece);
        }
        let promotes = man.piece == Piece::Pawn && mv.to.rank() == man.side.other().home_rank();
        if let Some(wing) = self.as_castling(mv) {
            self.check_castling(wing)?;
        } else if !self.reach(mv.from, man).contains(&mv.to) {
            return Err(Ignore::Unreachable);
        }
        match (promotes, mv.promotion) {
            (true, None) => return Err(Ignore::PromotionNeeded),
            (false, Some(_)) => return Err(Ignore::PromotionNotAllowed),
            _ => {}
        }
        if self.apply(mv).0.in_check(self.turn) {
            return Err(Ignore::KingInCheck);
        }
        Ok(())
    }

    /// 合法手の全部(元の升の読む順。昇格は強い順)。
    pub fn legal_moves(&self) -> Vec<Move> {
        let mut out = Vec::new();
        for (from, man) in self.men().filter(|(_, m)| m.side == self.turn) {
            let promotes =
                |to: Square| man.piece == Piece::Pawn && to.rank() == man.side.other().home_rank();
            for to in self.reach(from, man) {
                let plain = Move {
                    from,
                    to,
                    promotion: None,
                };
                // 王が取られるかは、昇格する種類によらない
                if self.moved(plain).0.in_check(self.turn) {
                    continue;
                }
                if promotes(to) {
                    out.extend(Piece::PROMOTIONS.map(|p| Move {
                        promotion: Some(p),
                        ..plain
                    }));
                } else {
                    out.push(plain);
                }
            }
            if man.piece == Piece::King {
                for wing in Wing::BOTH {
                    if self.check_castling(wing).is_ok() {
                        out.extend(Square::new(wing.files().1, from.rank()).map(|to| Move {
                            from,
                            to,
                            promotion: None,
                        }));
                    }
                }
            }
        }
        out
    }

    /// 手を当てた局面(合法かは見ない)。手番は相手に移る。
    pub fn apply(&self, mv: Move) -> (Position, Effect) {
        let (mut next, effect) = self.moved(mv);
        // アンパッサンの升は、実際に取れるときだけ残す(FIDE 9.2.3)
        if let Some(target) = next.en_passant {
            let can = [-1, 1]
                .into_iter()
                .filter_map(|df| target.offset(df, -next.turn.forward()))
                .any(|from| next.takes_en_passant(from, target));
            if !can {
                next.en_passant = None;
            }
        }
        (next, effect)
    }

    /// `from` の手番のポーンが、アンパッサンで `target` へ取りに行けるか(自分の王が取られないことも見る)。
    pub(super) fn takes_en_passant(&self, from: Square, target: Square) -> bool {
        let pawn = Man {
            side: self.turn,
            piece: Piece::Pawn,
        };
        let mv = Move {
            from,
            to: target,
            promotion: None,
        };
        self.at(from) == Some(pawn) && !self.moved(mv).0.in_check(self.turn)
    }

    /// 駒を動かす。2升進んだポーンの後ろの升は、取れるかを見ずに `en_passant` に入れる。
    fn moved(&self, mv: Move) -> (Position, Effect) {
        let mut next = self.clone();
        let mut effect = Effect::default();
        next.turn = self.turn.other();
        next.en_passant = None;
        let Some(man) = self.at(mv.from) else {
            return (next, effect);
        };
        let pawn = man.piece == Piece::Pawn;
        effect.pawn = pawn;
        // 取る駒: アンパッサンでは、先の升の手前にいるポーン
        let taken = if pawn && self.en_passant == Some(mv.to) {
            mv.to.offset(0, -man.side.forward())
        } else {
            Some(mv.to)
        };
        if let Some(at) = taken {
            effect.captured = self.at(at).map(|m| (m, at));
            next.cells[at] = None;
        }
        next.cells[mv.from] = None;
        next.cells[mv.to] = Some(Man {
            side: man.side,
            piece: mv.promotion.unwrap_or(man.piece),
        });
        if let Some(wing) = self.as_castling(mv) {
            effect.castled = Some(wing);
            let (rook, _, rook_to) = wing.files();
            let at = |f| Square::new(f, mv.from.rank());
            if let (Some(a), Some(b)) = (at(rook), at(rook_to)) {
                next.cells[b] = next.cells[a].take();
            }
        }
        if pawn && (mv.to.rank() - mv.from.rank()).abs() == 2 {
            next.en_passant = mv.from.offset(0, man.side.forward());
        }
        // 王かルークの元の升から動くか、そこで取られたら、権利を失う
        for side in Side::BOTH {
            for wing in Wing::BOTH {
                let touched = |f| {
                    let home = Square::new(f, side.home_rank());
                    home == Some(mv.from) || home == Some(mv.to)
                };
                if touched(4) || touched(wing.files().0) {
                    next.castling = next.castling.without(side, wing);
                }
            }
        }
        (next, effect)
    }

    /// K-04: 駒の種類だけから、どう指しても詰みが起きないと分かるか。
    pub fn is_dead(&self) -> bool {
        let rest: Vec<(Square, Man)> = self.men().filter(|(_, m)| m.piece != Piece::King).collect();
        match rest[..] {
            [] => true,
            [(_, m)] if m.piece == Piece::Knight => true,
            _ => {
                rest.iter().all(|(_, m)| m.piece == Piece::Bishop)
                    && rest
                        .iter()
                        .all(|(q, _)| q.is_light() == rest[0].0.is_light())
            }
        }
    }
}

/// FEN の先頭の4項目。jsonl と失敗の報告を読める長さにする。
impl fmt::Debug for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        super::notation::write_position(f, self)
    }
}
