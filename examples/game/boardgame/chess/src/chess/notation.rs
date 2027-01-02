//! 局面の表記(FEN)と、棋譜の表記(SAN。FIDE の付録 C)。

use std::fmt;
use std::str::FromStr;

use super::piece::{Castling, Man, Move, Piece, Side, Square, Wing};
use super::position::Position;

/// FEN で渡す局面(仕込みの引数)。空白を含むので、台本では `"…"` で囲む。
///
/// 読めるのは、規則の上で成り立つ局面だけ。アンパッサンの升は、実際に取れるときだけ残す。
#[derive(Clone, PartialEq, Eq)]
pub struct Fen {
    /// 局面
    pub position: Position,
    /// ポーンの動きも取りもない手の数(両者の手を1つずつ数える)
    pub quiet: u16,
    /// 何手目か(黒が指すと増える)
    pub number: u16,
}

/// 始めの局面。
pub const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

pub(super) fn write_position(f: &mut fmt::Formatter<'_>, p: &Position) -> fmt::Result {
    for (i, row) in p.cells.rows().iter().enumerate() {
        if i > 0 {
            f.write_str("/")?;
        }
        let mut gap = 0;
        for cell in row {
            match cell {
                None => gap += 1,
                Some(m) => {
                    if gap > 0 {
                        write!(f, "{gap}")?;
                        gap = 0;
                    }
                    write!(f, "{}", m.letter())?;
                }
            }
        }
        if gap > 0 {
            write!(f, "{gap}")?;
        }
    }
    f.write_str(match p.turn {
        Side::White => " w ",
        Side::Black => " b ",
    })?;
    if p.castling == Castling::default() {
        f.write_str("-")?;
    }
    for (c, side, wing) in RIGHTS {
        if p.castling.has(side, wing) {
            write!(f, "{c}")?;
        }
    }
    match p.en_passant {
        Some(at) => write!(f, " {at}"),
        None => f.write_str(" -"),
    }
}

const RIGHTS: [(char, Side, Wing); 4] = [
    ('K', Side::White, Wing::King),
    ('Q', Side::White, Wing::Queen),
    ('k', Side::Black, Wing::King),
    ('q', Side::Black, Wing::Queen),
];

impl fmt::Display for Fen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {} {}", self.position, self.quiet, self.number)
    }
}

impl fmt::Debug for Fen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Fen {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = |why: &str| format!("FEN が正しくありません({why}): {s}");
        let parts: Vec<&str> = s.split(' ').collect();
        let [board, turn, castling, en_passant, quiet, number] = parts[..] else {
            return Err(err("項目は6つ"));
        };
        let turn = match turn {
            "w" => Side::White,
            "b" => Side::Black,
            _ => return Err(err("手番は w か b")),
        };
        let mut p = Position::empty(turn);
        read_board(&mut p, board).ok_or_else(|| err("盤"))?;
        for side in Side::BOTH {
            let king = Man {
                side,
                piece: Piece::King,
            };
            if p.men().filter(|&(_, m)| m == king).count() != 1 {
                return Err(err("王は1つずつ"));
            }
        }
        if p.men()
            .any(|(q, m)| m.piece == Piece::Pawn && (q.rank() == 0 || q.rank() == 7))
        {
            return Err(err("ポーンは2〜7段目"));
        }
        if p.in_check(turn.other()) {
            return Err(err("手番でない側の王が取られる"));
        }
        if castling != "-" {
            for c in castling.chars() {
                let (_, side, wing) = RIGHTS
                    .into_iter()
                    .find(|r| r.0 == c)
                    .ok_or_else(|| err("キャスリングの権利"))?;
                let at_home = |file, piece| {
                    Square::new(file, side.home_rank()).and_then(|q| p.at(q))
                        == Some(Man { side, piece })
                };
                if p.castling.has(side, wing)
                    || !at_home(4, Piece::King)
                    || !at_home(wing.files().0, Piece::Rook)
                {
                    return Err(err("キャスリングの権利"));
                }
                p.castling = p.castling.with(side, wing);
            }
        }
        if en_passant != "-" {
            let target: Square = en_passant.parse().map_err(|_| err("アンパッサンの升"))?;
            read_en_passant(&mut p, target).ok_or_else(|| err("アンパッサンの升"))?;
        }
        let count = |text: &str, range: std::ops::RangeInclusive<u16>| {
            text.parse::<u16>().ok().filter(|n| range.contains(n))
        };
        Ok(Fen {
            quiet: count(quiet, 0..=150).ok_or_else(|| err("静かな手の数は 0〜150"))?,
            number: count(number, 1..=9999).ok_or_else(|| err("手数は 1〜9999"))?,
            position: p,
        })
    }
}

fn read_board(p: &mut Position, text: &str) -> Option<()> {
    let rows: Vec<&str> = text.split('/').collect();
    if rows.len() != 8 {
        return None;
    }
    for (rank, row) in (0..8).rev().zip(rows) {
        let mut file = 0;
        for c in row.chars() {
            match c {
                '1'..='8' => file += c as i32 - '0' as i32,
                _ => {
                    let at = Square::new(file, rank)?;
                    p.cells[at] = Some(Man::from_letter(c)?);
                    file += 1;
                }
            }
        }
        if file != 8 {
            return None;
        }
    }
    Some(())
}

/// 直前に相手のポーンが2升進んだ形かを確かめる。取れるポーンがなければ、升を持たない。
fn read_en_passant(p: &mut Position, target: Square) -> Option<()> {
    let up = p.turn.forward();
    let pawn = |side| {
        Some(Man {
            side,
            piece: Piece::Pawn,
        })
    };
    let fits = target.rank() == p.turn.other().home_rank() - 2 * up
        && p.at(target).is_none()
        && p.at(target.offset(0, up)?).is_none()
        && p.at(target.offset(0, -up)?) == pawn(p.turn.other());
    if !fits {
        return None;
    }
    p.en_passant = Some(target);
    let can = [-1, 1]
        .into_iter()
        .filter_map(|df| target.offset(df, -up))
        .any(|from| p.takes_en_passant(from, target));
    if !can {
        p.en_passant = None;
    }
    Some(())
}

/// 棋譜の表記(SAN)。`mv` は `p` の合法手であること。
///
/// 同じ種類の駒が同じ升へ行けるときは、列、段、両方の順で区別できる最も短いものを添える。
pub fn san(p: &Position, mv: Move) -> String {
    let Some(man) = p.at(mv.from) else {
        return mv.to_string();
    };
    let (next, effect) = p.apply(mv);
    let mut out = String::new();
    match (effect.castled, man.piece) {
        (Some(Wing::King), _) => out.push_str("O-O"),
        (Some(Wing::Queen), _) => out.push_str("O-O-O"),
        (None, Piece::Pawn) => {
            if effect.captured.is_some() {
                out.extend(mv.from.to_string().chars().next());
                out.push('x');
            }
            out.push_str(&mv.to.to_string());
            if let Some(piece) = mv.promotion {
                out.push('=');
                out.push(piece.letter().to_ascii_uppercase());
            }
        }
        (None, piece) => {
            out.push(piece.letter().to_ascii_uppercase());
            out.push_str(&origin(p, mv, man));
            if effect.captured.is_some() {
                out.push('x');
            }
            out.push_str(&mv.to.to_string());
        }
    }
    if next.in_check(next.turn) {
        out.push(if next.legal_moves().is_empty() {
            '#'
        } else {
            '+'
        });
    }
    out
}

/// 元の升の書き添え。
fn origin(p: &Position, mv: Move, man: Man) -> String {
    let rivals: Vec<Square> = p
        .men()
        .filter(|&(q, m)| m == man && q != mv.from)
        .map(|(from, _)| from)
        .filter(|&from| p.judge(Move { from, ..mv }).is_ok())
        .collect();
    let name = mv.from.to_string();
    if rivals.is_empty() {
        String::new()
    } else if rivals.iter().all(|q| q.file() != mv.from.file()) {
        name[..1].to_string()
    } else if rivals.iter().all(|q| q.rank() != mv.from.rank()) {
        name[1..].to_string()
    } else {
        name
    }
}
