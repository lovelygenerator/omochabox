//! 駒・升・持ち駒・手(SPEC 2 章)。

use std::fmt;
use std::str::FromStr;

use omochabox_kit::Coord;

/// 陣営。
#[derive(Clone, Copy, PartialEq, Eq, Hash, omochabox::Arg)]
pub enum Side {
    /// 先手(▲)
    Sente,
    /// 後手(△)
    Gote,
}

impl Side {
    /// 両方(先手、後手)。
    pub const BOTH: [Side; 2] = [Side::Sente, Side::Gote];

    /// 相手。
    pub fn other(self) -> Side {
        match self {
            Side::Sente => Side::Gote,
            Side::Gote => Side::Sente,
        }
    }

    /// 前へ進むと段がどう変わるか。
    pub fn forward(self) -> i32 {
        match self {
            Side::Sente => -1,
            Side::Gote => 1,
        }
    }

    /// 相手側の端から数えた段(一番奥が 1)。
    pub fn depth(self, at: Square) -> i32 {
        match self {
            Side::Sente => at.rank(),
            Side::Gote => 10 - at.rank(),
        }
    }

    /// 敵陣(奥の3段)か。
    pub fn in_camp(self, at: Square) -> bool {
        self.depth(at) <= 3
    }
}

/// 駒の種類(成る前)。並びは持ち駒を書く順。
#[derive(Clone, Copy, PartialEq, Eq, Hash, omochabox::Arg)]
pub enum Piece {
    /// 飛車
    Rook,
    /// 角行
    Bishop,
    /// 金将
    Gold,
    /// 銀将
    Silver,
    /// 桂馬
    Knight,
    /// 香車
    Lance,
    /// 歩兵
    Pawn,
    /// 玉将
    King,
}

impl Piece {
    /// 持ち駒になる種類。
    pub const HAND: [Piece; 7] = [
        Piece::Rook,
        Piece::Bishop,
        Piece::Gold,
        Piece::Silver,
        Piece::Knight,
        Piece::Lance,
        Piece::Pawn,
    ];

    /// 両者を合わせた枚数。
    pub fn total(self) -> u8 {
        match self {
            Piece::Rook | Piece::Bishop | Piece::King => 2,
            Piece::Gold | Piece::Silver | Piece::Knight | Piece::Lance => 4,
            Piece::Pawn => 18,
        }
    }

    /// 成れる種類か。
    pub fn can_promote(self) -> bool {
        !matches!(self, Piece::Gold | Piece::King)
    }

    /// 入玉宣言で数える点(大駒 5・小駒 1)。
    pub fn points(self) -> u32 {
        match self {
            Piece::Rook | Piece::Bishop => 5,
            Piece::King => 0,
            _ => 1,
        }
    }

    /// 成らずに進む先がなくなる奥の段の数(歩・香は 1、桂は 2)。
    pub fn dead_ranks(self) -> i32 {
        match self {
            Piece::Pawn | Piece::Lance => 1,
            Piece::Knight => 2,
            _ => 0,
        }
    }

    /// 表記の文字(大文字)。
    pub fn letter(self) -> char {
        match self {
            Piece::Rook => 'R',
            Piece::Bishop => 'B',
            Piece::Gold => 'G',
            Piece::Silver => 'S',
            Piece::Knight => 'N',
            Piece::Lance => 'L',
            Piece::Pawn => 'P',
            Piece::King => 'K',
        }
    }

    /// 大文字から種類を読む。
    pub fn from_letter(c: char) -> Option<Piece> {
        Piece::HAND
            .into_iter()
            .chain([Piece::King])
            .find(|p| p.letter() == c)
    }
}

type Dirs = &'static [(i32, i32)];

const AHEAD: Dirs = &[(0, 1)];
const STRAIGHT: Dirs = &[(0, 1), (1, 0), (0, -1), (-1, 0)];
const DIAGONAL: Dirs = &[(1, 1), (1, -1), (-1, -1), (-1, 1)];
const SILVER: Dirs = &[(0, 1), (1, 1), (-1, 1), (1, -1), (-1, -1)];
const GOLD: Dirs = &[(0, 1), (1, 1), (-1, 1), (1, 0), (-1, 0), (0, -1)];
const KNIGHT: Dirs = &[(1, 2), (-1, 2)];
/// 周りの8升。
pub(super) const AROUND: [(i32, i32); 8] = [
    (0, 1),
    (1, 1),
    (1, 0),
    (1, -1),
    (0, -1),
    (-1, -1),
    (-1, 0),
    (-1, 1),
];

/// 盤の上の駒。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Man {
    /// 陣営
    pub side: Side,
    /// 種類(成る前)
    pub piece: Piece,
    /// 成っているか
    pub promoted: bool,
}

impl Man {
    /// 1升だけ動ける向きと、止まるまで動ける向き。(右へ, 前へ)で、先手から見た値。
    pub fn moves(self) -> (Dirs, Dirs) {
        match (self.piece, self.promoted) {
            (Piece::King, _) => (&AROUND, &[]),
            (Piece::Rook, false) => (&[], STRAIGHT),
            (Piece::Rook, true) => (DIAGONAL, STRAIGHT),
            (Piece::Bishop, false) => (&[], DIAGONAL),
            (Piece::Bishop, true) => (STRAIGHT, DIAGONAL),
            (Piece::Silver, false) => (SILVER, &[]),
            (Piece::Knight, false) => (KNIGHT, &[]),
            (Piece::Lance, false) => (&[], AHEAD),
            (Piece::Pawn, false) => (AHEAD, &[]),
            (Piece::Gold, _) | (_, true) => (GOLD, &[]),
        }
    }

    /// SFEN の表記(先手は大文字、後手は小文字、成駒は `+` を付ける)。
    pub fn code(self) -> String {
        let letter = match self.side {
            Side::Sente => self.piece.letter(),
            Side::Gote => self.piece.letter().to_ascii_lowercase(),
        };
        let plus = if self.promoted { "+" } else { "" };
        format!("{plus}{letter}")
    }
}

/// 升。筋 1〜9(先手から見て右が1)と段 1〜9(上が1)。表記は `7g`(筋の数字と、段の a〜i)。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Square {
    file: u8,
    rank: u8,
}

impl Square {
    /// 筋と段(どちらも 1〜9)から作る。盤の外は `None`。
    pub fn new(file: i32, rank: i32) -> Option<Square> {
        ((1..=9).contains(&file) && (1..=9).contains(&rank)).then_some(Square {
            file: file as u8,
            rank: rank as u8,
        })
    }

    /// 筋(1〜9)。
    pub fn file(self) -> i32 {
        i32::from(self.file)
    }

    /// 段(1〜9)。
    pub fn rank(self) -> i32 {
        i32::from(self.rank)
    }

    /// `side` から見て右へ `right`、前へ `ahead` の升。盤の外は `None`。
    pub fn offset(self, side: Side, (right, ahead): (i32, i32)) -> Option<Square> {
        let up = side.forward();
        Square::new(self.file() + right * up, self.rank() + ahead * up)
    }

    /// `self` から `to` へのずれを、`side` から見た(右へ, 前へ)で返す。
    pub fn toward(self, side: Side, to: Square) -> (i32, i32) {
        let up = side.forward();
        (
            (to.file() - self.file()) * up,
            (to.rank() - self.rank()) * up,
        )
    }
}

/// 格子の左の列が9筋。
impl Coord for Square {
    fn xy(self) -> (i32, i32) {
        (9 - self.file(), self.rank() - 1)
    }

    /// `Grid` が盤の中だけを渡す。
    fn from_xy(x: i32, y: i32) -> Self {
        Square {
            file: (9 - x) as u8,
            rank: (y + 1) as u8,
        }
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.file, char::from(b'a' + self.rank - 1))
    }
}

/// 失敗の報告と jsonl で読みやすいよう、表記は `Display` と同じ。
impl fmt::Debug for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Square {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match *s.as_bytes() {
            [f @ b'1'..=b'9', r @ b'a'..=b'i'] => Ok(Square {
                file: f - b'0',
                rank: r - b'a' + 1,
            }),
            _ => Err(format!("升は 1a〜9i です: {s}")),
        }
    }
}

/// 両者の持ち駒の枚数。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Hands([[u8; 7]; 2]);

impl Hands {
    /// 枚数。玉は 0。
    pub fn count(&self, side: Side, piece: Piece) -> u8 {
        self.0[side as usize]
            .get(piece as usize)
            .copied()
            .unwrap_or(0)
    }

    /// 持っている種類と枚数(持ち駒を書く順)。
    pub fn iter(&self, side: Side) -> impl Iterator<Item = (Piece, u8)> + '_ {
        Piece::HAND
            .into_iter()
            .map(move |p| (p, self.count(side, p)))
            .filter(|&(_, n)| n > 0)
    }

    /// `n` 枚増やす。玉は持ち駒にならない。
    pub(super) fn add(&mut self, side: Side, piece: Piece, n: u8) {
        if let Some(count) = self.0[side as usize].get_mut(piece as usize) {
            *count += n;
        }
    }

    /// 1枚減らす。
    pub(super) fn take(&mut self, side: Side, piece: Piece) {
        if let Some(count) = self.0[side as usize].get_mut(piece as usize) {
            *count = count.saturating_sub(1);
        }
    }
}

/// 手。USI と同じ1語で書く。動かす手は `7g7f`、成る手は `8h2b+`、打つ手は `P*5e`。
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Move {
    /// 盤の駒を動かす
    Go {
        /// 元の升
        from: Square,
        /// 先の升
        to: Square,
        /// 成るか
        promote: bool,
    },
    /// 持ち駒を打つ
    Drop {
        /// 種類
        piece: Piece,
        /// 打つ升
        to: Square,
    },
}

impl Move {
    /// 先の升。
    pub fn to(self) -> Square {
        match self {
            Move::Go { to, .. } | Move::Drop { to, .. } => to,
        }
    }
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Move::Go { from, to, promote } => {
                write!(f, "{from}{to}{}", if *promote { "+" } else { "" })
            }
            Move::Drop { piece, to } => write!(f, "{}*{to}", piece.letter()),
        }
    }
}

impl fmt::Debug for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Move {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || format!("手は 7g7f・8h2b+(成る)・P*5e(打つ)の形です: {s}");
        let square = |t: Option<&str>| t.and_then(|t| t.parse().ok()).ok_or_else(err);
        if let Some((piece, to)) = s.split_once('*') {
            let mut letters = piece.chars();
            let (Some(c), None) = (letters.next(), letters.next()) else {
                return Err(err());
            };
            let piece = Piece::from_letter(c)
                .filter(|p| *p != Piece::King)
                .ok_or_else(err)?;
            let to = square(Some(to))?;
            return Ok(Move::Drop { piece, to });
        }
        let (body, promote) = match s.strip_suffix('+') {
            Some(body) => (body, true),
            None => (s, false),
        };
        Ok(Move::Go {
            from: square(body.get(..2))?,
            to: square(body.get(2..))?,
            promote,
        })
    }
}
