//! 状態・差分などの値を、1行の文字列(台本・通信と同じ書式)に書き出して読み戻す仕組み。
//!
//! 外部の直列化ライブラリ(serde など)に依存せず、`quote_arg` / `split_line` と同じ
//! 「空白区切りの語。空白などを含む語は `"…"` で囲む」書式を使う。
//! 書式は版をまたいでも変えない(通信・保存で交換するため)。
//!
//! 利用者は状態の型に [`Wire`] を実装する(`encode` と `decode` を、同じ順に語を書く/読むだけ)。
//!
//! ```
//! use omochabox::wire::{Reader, Wire, WireError, Writer};
//!
//! #[derive(Debug, PartialEq)]
//! struct Bomb { fuse: Option<u32>, exploded: bool }
//!
//! impl Wire for Bomb {
//!     fn encode(&self, w: &mut Writer) {
//!         self.fuse.encode(w);
//!         self.exploded.encode(w);
//!     }
//!     fn decode(r: &mut Reader) -> Result<Self, WireError> {
//!         Ok(Bomb { fuse: Wire::decode(r)?, exploded: Wire::decode(r)? })
//!     }
//! }
//!
//! let line = Bomb { fuse: Some(3), exploded: false }.to_line();
//! assert_eq!(line, "some 3 false");
//! assert_eq!(Bomb::from_line(&line).unwrap(), Bomb { fuse: Some(3), exploded: false });
//! ```

use crate::rule::{push_quoted, SplitLineError, Words};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

/// 書き出し・読み戻しに失敗した。
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum WireError {
    /// 行を語に区切れなかった(引用符の誤りなど)
    BadLine(SplitLineError),
    /// 語が足りない(途中で終わった)
    UnexpectedEnd,
    /// 読み終わったのに語が余っている
    TrailingWords(usize),
    /// 語を値として読めなかった
    BadWord {
        /// 読もうとした型の説明
        what: &'static str,
        /// 読めなかった語
        word: String,
    },
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireError::BadLine(e) => write!(f, "行を読めません: {e}"),
            WireError::UnexpectedEnd => write!(f, "語が足りません"),
            WireError::TrailingWords(n) => write!(f, "語が{n}個余っています"),
            WireError::BadWord { what, word } => write!(f, "{what}として読めません: 「{word}」"),
        }
    }
}

impl std::error::Error for WireError {}

/// 語を並べて1行にする書き手。
#[derive(Default, Debug)]
pub struct Writer {
    line: String,
}

impl Writer {
    /// 空の書き手を作る
    pub fn new() -> Self {
        Self::default()
    }

    /// 空白を含まない語をそのまま足す(数値・列挙子の名前など)
    pub fn word(&mut self, word: impl fmt::Display) {
        self.separate();
        let start = self.line.len();
        write!(self.line, "{word}").expect("String への書き込みは失敗しない");
        debug_assert!(
            self.line.len() > start && !self.line[start..].contains(char::is_whitespace),
            "word は空白を含まない語だけ。文字列は text を使う"
        );
    }

    /// 任意の文字列を足す(必要なら引用符で囲む)
    pub fn text(&mut self, text: &str) {
        self.separate();
        push_quoted(&mut self.line, text);
    }

    /// 2つ目からの語の前に空白を置く
    fn separate(&mut self) {
        if !self.line.is_empty() {
            self.line.push(' ');
        }
    }

    /// 1行にまとめる
    pub fn finish(self) -> String {
        self.line
    }
}

/// 1行を語に区切って、先頭から順に読む読み手。
#[derive(Debug)]
pub struct Reader {
    words: Words,
    pos: usize,
}

impl Reader {
    /// 1行から作る
    ///
    /// # Errors
    ///
    /// 行を語に区切れないとき(`BadLine`)。
    pub fn new(line: &str) -> Result<Self, WireError> {
        Ok(Self {
            words: Words::split(line).map_err(WireError::BadLine)?,
            pos: 0,
        })
    }

    /// 次の語を取る
    ///
    /// # Errors
    ///
    /// 語が残っていないとき(`UnexpectedEnd`)。
    pub fn word(&mut self) -> Result<&str, WireError> {
        let word = self.words.get(self.pos).ok_or(WireError::UnexpectedEnd)?;
        self.pos += 1;
        Ok(word)
    }

    /// 次の語を `FromStr` で読む
    ///
    /// # Errors
    ///
    /// 語が残っていない(`UnexpectedEnd`)か、`T` として読めない(`BadWord`)とき。
    pub fn parse<T: std::str::FromStr>(&mut self, what: &'static str) -> Result<T, WireError> {
        let word = self.word()?;
        word.parse().map_err(|_| WireError::BadWord {
            what,
            word: word.to_string(),
        })
    }

    /// 次の語を文字列として取る(`Writer::text` の逆)
    ///
    /// # Errors
    ///
    /// 語が残っていないとき(`UnexpectedEnd`)。
    pub fn text(&mut self) -> Result<String, WireError> {
        self.word().map(str::to_string)
    }

    /// 語が余っていないことを確かめる
    ///
    /// # Errors
    ///
    /// 語が余っているとき(`TrailingWords`)。
    pub fn end(&self) -> Result<(), WireError> {
        match self.words.len() - self.pos {
            0 => Ok(()),
            n => Err(WireError::TrailingWords(n)),
        }
    }
}

/// 1行の文字列に書き出して、読み戻せる値。
///
/// 約束: `decode` は `encode` が書いた語を同じ順に読み、`decode(encode(x)) == x` になること。
/// 書式は版をまたいで変えない(通信・保存で交換する)。
pub trait Wire: Sized {
    /// 語を書く
    fn encode(&self, w: &mut Writer);
    /// 語を読む
    ///
    /// # Errors
    ///
    /// 語が足りない・読めないときは [`Reader`] のエラーを返す。
    fn decode(r: &mut Reader) -> Result<Self, WireError>;

    /// 1行の文字列にする
    fn to_line(&self) -> String {
        let mut w = Writer::new();
        self.encode(&mut w);
        w.finish()
    }

    /// 1行の文字列から読み戻す(余った語はエラー)
    ///
    /// # Errors
    ///
    /// 行を語に区切れない・語が足りない・読めない・余っているとき(`WireError` の各場合)。
    fn from_line(line: &str) -> Result<Self, WireError> {
        let mut r = Reader::new(line)?;
        let value = Self::decode(&mut r)?;
        r.end()?;
        Ok(value)
    }
}

macro_rules! wire_number {
    ($($t:ty),*) => {$(
        impl Wire for $t {
            fn encode(&self, w: &mut Writer) {
                w.word(self);
            }
            fn decode(r: &mut Reader) -> Result<Self, WireError> {
                r.parse(stringify!($t))
            }
        }
    )*};
}
wire_number!(u8, u16, u32, u64, i8, i16, i32, i64, usize);

impl Wire for bool {
    fn encode(&self, w: &mut Writer) {
        w.word(self);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        r.parse("bool")
    }
}

impl Wire for String {
    fn encode(&self, w: &mut Writer) {
        w.text(self);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        r.text()
    }
}

impl<T: Wire> Wire for Option<T> {
    fn encode(&self, w: &mut Writer) {
        match self {
            None => w.word("none"),
            Some(v) => {
                w.word("some");
                v.encode(w);
            }
        }
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        match r.word()? {
            "none" => Ok(None),
            "some" => Ok(Some(T::decode(r)?)),
            other => Err(WireError::BadWord {
                what: "none / some",
                word: other.to_string(),
            }),
        }
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn encode(&self, w: &mut Writer) {
        w.word(self.len());
        for v in self {
            v.encode(w);
        }
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        let len: usize = r.parse("要素数")?;
        // 壊れた入力で巨大な確保をしないよう、容量は先取りしない
        let mut out = Vec::new();
        for _ in 0..len {
            out.push(T::decode(r)?);
        }
        Ok(out)
    }
}

impl<K: Wire + Ord, V: Wire> Wire for BTreeMap<K, V> {
    /// 要素数のあと、キーの昇順に `キー 値` を並べる
    fn encode(&self, w: &mut Writer) {
        w.word(self.len());
        for (k, v) in self {
            k.encode(w);
            v.encode(w);
        }
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        let len: usize = r.parse("要素数")?;
        let mut out = BTreeMap::new();
        for _ in 0..len {
            let k = K::decode(r)?;
            let v = V::decode(r)?;
            out.insert(k, v);
        }
        Ok(out)
    }
}

impl<T: Wire + Ord> Wire for BTreeSet<T> {
    /// 要素数のあと、昇順に要素を並べる
    fn encode(&self, w: &mut Writer) {
        w.word(self.len());
        for v in self {
            v.encode(w);
        }
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        let len: usize = r.parse("要素数")?;
        let mut out = BTreeSet::new();
        for _ in 0..len {
            out.insert(T::decode(r)?);
        }
        Ok(out)
    }
}

impl<T: Wire, const N: usize> Wire for [T; N] {
    /// 長さは型で決まるので書かず、要素だけを並べる
    fn encode(&self, w: &mut Writer) {
        for v in self {
            v.encode(w);
        }
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        let mut items = Vec::with_capacity(N);
        for _ in 0..N {
            items.push(T::decode(r)?);
        }
        match items.try_into() {
            Ok(array) => Ok(array),
            // 上で N 個読んだので長さは必ず合う
            Err(_) => Err(WireError::UnexpectedEnd),
        }
    }
}

impl<A: Wire, B: Wire> Wire for (A, B) {
    fn encode(&self, w: &mut Writer) {
        self.0.encode(w);
        self.1.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok((A::decode(r)?, B::decode(r)?))
    }
}

/// 古い状態と新しい状態の差分を求め、古い状態に当てて新しい状態にできる型。
///
/// 約束: `old.apply(&Diff::diff(&old, &new))` のあと `old == new` になること。
/// 差分が空(変わっていない)なら `diff` は `None` を返す。
pub trait Diff: Sized {
    /// 差分の型
    type Delta: Clone + fmt::Debug;
    /// `old` から `new` への差分。変わっていなければ `None`
    fn diff(old: &Self, new: &Self) -> Option<Self::Delta>;
    /// 差分を当てて状態を進める
    fn apply(&mut self, delta: &Self::Delta);
}
