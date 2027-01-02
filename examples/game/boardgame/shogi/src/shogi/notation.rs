//! 局面の表記(SFEN)と、棋譜の表記(日本将棋連盟の「棋譜の表記方法」)。

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use super::piece::{Man, Move, Piece, Side, Square};
use super::position::Position;
use super::MOVE_LIMIT;

/// SFEN で渡す局面(仕込みの引数)。空白を含むので、台本では `"…"` で囲む。
///
/// 読めるのは、規則の上で成り立つ局面だけ。
#[derive(Clone, PartialEq, Eq)]
pub struct Sfen {
    /// 局面
    pub position: Position,
    /// 次が何手目か
    pub number: u16,
}

/// 始めの局面。
pub const START: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";

pub(super) fn write_position(f: &mut fmt::Formatter<'_>, p: &Position) -> fmt::Result {
    for (i, row) in p.cells.rows().iter().enumerate() {
        if i > 0 {
            f.write_str("/")?;
        }
        let mut gap = 0;
        for cell in row {
            if cell.is_some() && gap > 0 {
                write!(f, "{gap}")?;
                gap = 0;
            }
            match cell {
                None => gap += 1,
                Some(m) => f.write_str(&m.code())?,
            }
        }
        if gap > 0 {
            write!(f, "{gap}")?;
        }
    }
    f.write_str(match p.turn {
        Side::Sente => " b ",
        Side::Gote => " w ",
    })?;
    if Side::BOTH.iter().all(|s| p.hands.iter(*s).next().is_none()) {
        return f.write_str("-");
    }
    for side in Side::BOTH {
        for (piece, n) in p.hands.iter(side) {
            if n > 1 {
                write!(f, "{n}")?;
            }
            let man = Man {
                side,
                piece,
                promoted: false,
            };
            f.write_str(&man.code())?;
        }
    }
    Ok(())
}

impl fmt::Display for Sfen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {}", self.position, self.number)
    }
}

impl fmt::Debug for Sfen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

fn read_man(c: char, promoted: bool) -> Option<Man> {
    let side = if c.is_ascii_uppercase() {
        Side::Sente
    } else {
        Side::Gote
    };
    let piece = Piece::from_letter(c.to_ascii_uppercase())?;
    (!promoted || piece.can_promote()).then_some(Man {
        side,
        piece,
        promoted,
    })
}

fn read_board(p: &mut Position, text: &str) -> Option<()> {
    let rows: Vec<&str> = text.split('/').collect();
    if rows.len() != 9 {
        return None;
    }
    for (rank, row) in (1..).zip(rows) {
        let mut file = 9;
        let mut promoted = false;
        for c in row.chars() {
            match c {
                '+' if !promoted => promoted = true,
                '1'..='9' if !promoted => file -= c as i32 - '0' as i32,
                _ => {
                    let at = Square::new(file, rank)?;
                    p.cells[at] = Some(read_man(c, promoted)?);
                    promoted = false;
                    file -= 1;
                }
            }
        }
        if file != 0 || promoted {
            return None;
        }
    }
    Some(())
}

fn read_hands(p: &mut Position, text: &str) -> Option<()> {
    if text == "-" {
        return Some(());
    }
    let mut count = String::new();
    for c in text.chars() {
        if c.is_ascii_digit() {
            count.push(c);
            continue;
        }
        let man = read_man(c, false).filter(|m| m.piece != Piece::King)?;
        let n = match count.as_str() {
            "" => 1,
            text => text.parse().ok().filter(|n| (2..=18).contains(n))?,
        };
        if p.hands.count(man.side, man.piece) > 0 {
            return None;
        }
        p.hands.add(man.side, man.piece, n);
        count.clear();
    }
    (!text.is_empty() && count.is_empty()).then_some(())
}

/// 規則の上で成り立つ局面か。成り立たなければ理由。
fn check(p: &Position) -> Result<(), &'static str> {
    for side in Side::BOTH {
        let men: Vec<(Square, Man)> = p.men().filter(|(_, m)| m.side == side).collect();
        if men.iter().filter(|(_, m)| m.piece == Piece::King).count() != 1 {
            return Err("玉は1枚ずつ");
        }
        let plain = || men.iter().filter(|(_, m)| !m.promoted);
        if plain().any(|(at, m)| side.depth(*at) <= m.piece.dead_ranks()) {
            return Err("行き所のない駒");
        }
        let pawns = |file| plain().filter(move |(q, m)| m.piece == Piece::Pawn && q.file() == file);
        if (1..=9).any(|file| pawns(file).count() > 1) {
            return Err("二歩");
        }
    }
    for piece in Piece::HAND {
        let board = p.men().filter(|(_, m)| m.piece == piece).count();
        let held: u8 = Side::BOTH.iter().map(|s| p.hands.count(*s, piece)).sum();
        if board + usize::from(held) > usize::from(piece.total()) {
            return Err("駒が多い");
        }
    }
    if p.in_check(p.turn.other()) {
        return Err("手番でない側の玉が取られる");
    }
    Ok(())
}

impl FromStr for Sfen {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = |why: &str| format!("SFEN が正しくありません({why}): {s}");
        let parts: Vec<&str> = s.split(' ').collect();
        let [board, turn, hands, number] = parts[..] else {
            return Err(err("項目は4つ"));
        };
        let turn = match turn {
            "b" => Side::Sente,
            "w" => Side::Gote,
            _ => return Err(err("手番は b か w")),
        };
        let mut position = Position::empty(turn);
        read_board(&mut position, board).ok_or_else(|| err("盤"))?;
        read_hands(&mut position, hands).ok_or_else(|| err("持ち駒"))?;
        check(&position).map_err(err)?;
        let number = number
            .parse()
            .ok()
            .filter(|n| (1..=MOVE_LIMIT).contains(n))
            .ok_or_else(|| err("手数は 1〜500"))?;
        Ok(Sfen { position, number })
    }
}

/// 陣営の印。
pub fn mark(side: Side) -> char {
    match side {
        Side::Sente => '▲',
        Side::Gote => '△',
    }
}

/// 駒の名前(棋譜に書く1〜2字)。
pub fn name(piece: Piece, promoted: bool) -> &'static str {
    match (piece, promoted) {
        (Piece::Rook, false) => "飛",
        (Piece::Rook, true) => "龍",
        (Piece::Bishop, false) => "角",
        (Piece::Bishop, true) => "馬",
        (Piece::Gold, _) => "金",
        (Piece::Silver, false) => "銀",
        (Piece::Silver, true) => "成銀",
        (Piece::Knight, false) => "桂",
        (Piece::Knight, true) => "成桂",
        (Piece::Lance, false) => "香",
        (Piece::Lance, true) => "成香",
        (Piece::Pawn, false) => "歩",
        (Piece::Pawn, true) => "と",
        (Piece::King, _) => "玉",
    }
}

/// 升の棋譜での書き方(`７六`)。
pub fn place(at: Square) -> String {
    let pick = |text: &str, n: i32| text.chars().nth(n as usize - 1);
    let file = pick("１２３４５６７８９", at.file());
    let rank = pick("一二三四五六七八九", at.rank());
    file.into_iter().chain(rank).collect()
}

/// 棋譜の表記。`mv` は `p` の合法手、`last` は直前の手の先の升。
pub fn kifu(p: &Position, mv: Move, last: Option<Square>) -> String {
    let side = p.turn;
    let to = mv.to();
    let mut out = String::from(mark(side));
    if last == Some(to) {
        out.push('同');
    } else {
        out.push_str(&place(to));
    }
    match mv {
        Move::Drop { piece, .. } => {
            out.push_str(name(piece, false));
            let man = Man {
                side,
                piece,
                promoted: false,
            };
            if !movers(p, man, to).is_empty() {
                out.push('打');
            }
        }
        Move::Go { from, promote, .. } => {
            let Some(man) = p.at(from) else {
                return mv.to_string();
            };
            out.push_str(name(man.piece, man.promoted));
            out.push_str(&origin(p, man, from, to));
            if promote {
                out.push('成');
            } else if Position::may_promote(man, from, to) {
                out.push_str("不成");
            }
        }
    }
    out
}

/// 同じ種類の駒のうち、その升へ動けるもの。
fn movers(p: &Position, man: Man, to: Square) -> Vec<Square> {
    let can = |from| {
        [false, true]
            .into_iter()
            .any(|promote| p.judge(Move::Go { from, to, promote }).is_ok())
    };
    p.men()
        .filter(|&(_, m)| m == man)
        .map(|(at, _)| at)
        .filter(|&at| can(at))
        .collect()
}

/// 元の升の書き添え。動作(上・寄・引)だけで決まれば動作、次に直・左・右、決まらなければ両方を書く。
fn origin(p: &Position, man: Man, from: Square, to: Square) -> String {
    let rivals: Vec<Square> = movers(p, man, to)
        .into_iter()
        .filter(|&q| q != from)
        .collect();
    if rivals.is_empty() {
        return String::new();
    }
    // 指した側から見た、元の升から先の升へのずれ
    let shift = |q: Square| q.toward(man.side, to);
    let motion = |q: Square| shift(q).1.signum();
    let verb = match motion(from) {
        1 => "上",
        0 => "寄",
        _ => "引",
    };
    if rivals.iter().all(|&q| motion(q) != motion(from)) {
        return verb.into();
    }
    // 大駒は「直」を使わず、もう1枚と比べた左右で書く
    let big = matches!(man.piece, Piece::Rook | Piece::Bishop);
    if !big && shift(from) == (0, 1) {
        return "直".into();
    }
    // 先の升へ右向きに動く駒は、左にいる
    let hand = |q: Square| {
        if big {
            shift(from).0.cmp(&shift(q).0)
        } else {
            shift(q).0.cmp(&0)
        }
    };
    let mine = if big { hand(rivals[0]) } else { hand(from) };
    let word = match mine {
        Ordering::Greater => "左",
        _ => "右",
    };
    if big || rivals.iter().all(|&q| hand(q) != mine) {
        word.into()
    } else {
        format!("{word}{verb}")
    }
}
