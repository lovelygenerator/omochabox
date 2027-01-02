//! 駒・升・手(SPEC 2 章)。

use std::fmt;
use std::str::FromStr;

use omochabox_kit::Coord;

/// 陣営。白が先手。
#[derive(Clone, Copy, PartialEq, Eq, Hash, omochabox::Arg)]
pub enum Side {
    /// 白(先手)
    White,
    /// 黒(後手)
    Black,
}

impl Side {
    /// 両方(白、黒)。
    pub const BOTH: [Side; 2] = [Side::White, Side::Black];

    /// 相手。
    pub fn other(self) -> Side {
        match self {
            Side::White => Side::Black,
            Side::Black => Side::White,
        }
    }

    /// 駒を並べる段(0 = 1段目)。
    pub fn home_rank(self) -> i32 {
        match self {
            Side::White => 0,
            Side::Black => 7,
        }
    }

    /// ポーンの進む向き。
    pub fn forward(self) -> i32 {
        match self {
            Side::White => 1,
            Side::Black => -1,
        }
    }
}

/// 駒の種類。
#[derive(Clone, Copy, PartialEq, Eq, Hash, omochabox::Arg)]
pub enum Piece {
    /// ポーン
    Pawn,
    /// ナイト
    Knight,
    /// ビショップ
    Bishop,
    /// ルーク
    Rook,
    /// クイーン
    Queen,
    /// キング
    King,
}

impl Piece {
    /// 昇格できる種類(強い順)。
    pub const PROMOTIONS: [Piece; 4] = [Piece::Queen, Piece::Rook, Piece::Bishop, Piece::Knight];

    /// 表記の文字(小文字)。
    pub fn letter(self) -> char {
        match self {
            Piece::Pawn => 'p',
            Piece::Knight => 'n',
            Piece::Bishop => 'b',
            Piece::Rook => 'r',
            Piece::Queen => 'q',
            Piece::King => 'k',
        }
    }

    /// 小文字から種類を読む。
    pub fn from_letter(c: char) -> Option<Piece> {
        Piece::ALL_PIECES.into_iter().find(|p| p.letter() == c)
    }

    const ALL_PIECES: [Piece; 6] = [
        Piece::Pawn,
        Piece::Knight,
        Piece::Bishop,
        Piece::Rook,
        Piece::Queen,
        Piece::King,
    ];
}

/// 盤の上の駒(陣営と種類)。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Man {
    /// 陣営
    pub side: Side,
    /// 種類
    pub piece: Piece,
}

impl Man {
    /// FEN の文字(白は大文字、黒は小文字)。
    pub fn letter(self) -> char {
        match self.side {
            Side::White => self.piece.letter().to_ascii_uppercase(),
            Side::Black => self.piece.letter(),
        }
    }

    /// FEN の文字から読む。
    pub fn from_letter(c: char) -> Option<Man> {
        let side = if c.is_ascii_uppercase() {
            Side::White
        } else {
            Side::Black
        };
        let piece = Piece::from_letter(c.to_ascii_lowercase())?;
        Some(Man { side, piece })
    }
}

/// 升。列 a〜h と段 1〜8(白から見て下が1)。表記は `e4`。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Square {
    file: u8,
    rank: u8,
}

impl Square {
    /// 列(0 = a)と段(0 = 1段目)から作る。盤の外は `None`。
    pub fn new(file: i32, rank: i32) -> Option<Square> {
        ((0..8).contains(&file) && (0..8).contains(&rank)).then_some(Square {
            file: file as u8,
            rank: rank as u8,
        })
    }

    /// 列(0 = a)。
    pub fn file(self) -> i32 {
        i32::from(self.file)
    }

    /// 段(0 = 1段目)。
    pub fn rank(self) -> i32 {
        i32::from(self.rank)
    }

    /// 列に `df`、段に `dr` を足した升。盤の外は `None`。
    pub fn offset(self, df: i32, dr: i32) -> Option<Square> {
        Square::new(self.file() + df, self.rank() + dr)
    }

    /// 明るい升か。
    pub fn is_light(self) -> bool {
        (self.file + self.rank) % 2 == 1
    }
}

/// 格子の上の行が8段目。
impl Coord for Square {
    fn xy(self) -> (i32, i32) {
        (self.file(), 7 - self.rank())
    }

    /// `Grid` が盤の中だけを渡す。
    fn from_xy(x: i32, y: i32) -> Self {
        Square {
            file: x as u8,
            rank: (7 - y) as u8,
        }
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", char::from(b'a' + self.file), self.rank + 1)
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
            [f @ b'a'..=b'h', r @ b'1'..=b'8'] => Ok(Square {
                file: f - b'a',
                rank: r - b'1',
            }),
            _ => Err(format!("升は a1〜h8 です: {s}")),
        }
    }
}

/// 手。元の升・先の升・昇格をつなげた1語で書く(`e2e4`・`e7e8q`。UCI と同じ)。
/// キャスリングは王の動きで書く(`e1g1`)。
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Move {
    /// 元の升
    pub from: Square,
    /// 先の升
    pub to: Square,
    /// 昇格する種類
    pub promotion: Option<Piece>,
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.from, self.to)?;
        match self.promotion {
            Some(p) => write!(f, "{}", p.letter()),
            None => Ok(()),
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
        let err = || format!("手は e2e4 か e7e8q(昇格は q r b n)の形です: {s}");
        if !s.is_ascii() || !(4..=5).contains(&s.len()) {
            return Err(err());
        }
        let promotion = match s[4..].chars().next() {
            None => None,
            Some(c) => Some(
                Piece::from_letter(c)
                    .filter(|p| Piece::PROMOTIONS.contains(p))
                    .ok_or_else(err)?,
            ),
        };
        Ok(Move {
            from: s[..2].parse().map_err(|_| err())?,
            to: s[2..4].parse().map_err(|_| err())?,
            promotion,
        })
    }
}

/// キャスリングの側。
#[derive(Clone, Copy, PartialEq, Eq, Hash, omochabox::Arg)]
pub enum Wing {
    /// キング側(短い)
    King,
    /// クイーン側(長い)
    Queen,
}

impl Wing {
    /// 両方(キング側、クイーン側)。
    pub const BOTH: [Wing; 2] = [Wing::King, Wing::Queen];

    /// ルークの元の列・王の先の列・ルークの先の列。
    pub fn files(self) -> (i32, i32, i32) {
        match self {
            Wing::King => (7, 6, 5),
            Wing::Queen => (0, 2, 3),
        }
    }
}

/// 残っているキャスリングの権利。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Castling(u8);

impl Castling {
    fn bit(side: Side, wing: Wing) -> u8 {
        1 << (side as u8 * 2 + wing as u8)
    }

    /// 権利があるか。
    pub fn has(self, side: Side, wing: Wing) -> bool {
        self.0 & Self::bit(side, wing) != 0
    }

    /// 足した権利。
    pub fn with(self, side: Side, wing: Wing) -> Castling {
        Castling(self.0 | Self::bit(side, wing))
    }

    /// 除いた権利。
    pub fn without(self, side: Side, wing: Wing) -> Castling {
        Castling(self.0 & !Self::bit(side, wing))
    }
}
