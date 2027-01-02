//! Writes values such as states and diffs as one line of text (the format scripts and networking use) and reads
//! them back.
//!
//! It does not depend on an external serialization library such as serde. The format is the one of
//! `quote_arg` / `split_line`: words separated by spaces, where a word that contains spaces and the like is
//! wrapped in `"…"`. The format does not change between versions, because it is exchanged over networks and saves.
//!
//! Implement [`Wire`] for your state type: `encode` and `decode` just write and read words in the same order.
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
use crate::{__pick as pick, __tr as tr};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

/// Writing or reading back failed.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum WireError {
    /// The line could not be split into words (for example, a quoting mistake)
    BadLine(SplitLineError),
    /// There are too few words (the line ended early)
    UnexpectedEnd,
    /// Words are left over after reading
    TrailingWords(usize),
    /// A word could not be read as a value
    BadWord {
        /// What was being read
        what: &'static str,
        /// The word that could not be read
        word: String,
    },
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireError::BadLine(e) => write!(
                f,
                "{}",
                tr!("cannot read the line: {e}", "行を読めません: {e}")
            ),
            WireError::UnexpectedEnd => write!(
                f,
                "{}",
                tr!(
                    "unexpected end of line: a word is missing",
                    "語が足りません"
                )
            ),
            WireError::TrailingWords(n) => write!(
                f,
                "{}",
                tr!(
                    "{n} extra word(s) at the end of the line",
                    "語が{n}個余っています"
                )
            ),
            WireError::BadWord { what, word } => write!(
                f,
                "{}",
                tr!(
                    "cannot read `{word}` as {what}",
                    "{what}として読めません: 「{word}」"
                )
            ),
        }
    }
}

impl std::error::Error for WireError {}

/// A writer that joins words into one line.
#[derive(Default, Debug)]
pub struct Writer {
    line: String,
}

impl Writer {
    /// Creates an empty writer
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a word without spaces as is (numbers, variant names and so on)
    pub fn word(&mut self, word: impl fmt::Display) {
        self.separate();
        let start = self.line.len();
        write!(self.line, "{word}").expect("writing to a String does not fail");
        debug_assert!(
            self.line.len() > start && !self.line[start..].contains(char::is_whitespace),
            "{}",
            tr!(
                "word only takes words without spaces; use text for strings",
                "word は空白を含まない語だけ。文字列は text を使う"
            )
        );
    }

    /// Adds any string, quoting it when needed
    pub fn text(&mut self, text: &str) {
        self.separate();
        push_quoted(&mut self.line, text);
    }

    /// Puts a space before the second and later words
    fn separate(&mut self) {
        if !self.line.is_empty() {
            self.line.push(' ');
        }
    }

    /// Returns the finished line
    pub fn finish(self) -> String {
        self.line
    }
}

/// A reader that splits one line into words and reads them from the start.
#[derive(Debug)]
pub struct Reader {
    words: Words,
    pos: usize,
}

impl Reader {
    /// Creates a reader from one line
    ///
    /// # Errors
    ///
    /// If the line cannot be split into words (`BadLine`).
    pub fn new(line: &str) -> Result<Self, WireError> {
        Ok(Self {
            words: Words::split(line).map_err(WireError::BadLine)?,
            pos: 0,
        })
    }

    /// Takes the next word
    ///
    /// # Errors
    ///
    /// If no word is left (`UnexpectedEnd`).
    pub fn word(&mut self) -> Result<&str, WireError> {
        let word = self.words.get(self.pos).ok_or(WireError::UnexpectedEnd)?;
        self.pos += 1;
        Ok(word)
    }

    /// Reads the next word with `FromStr`
    ///
    /// # Errors
    ///
    /// If no word is left (`UnexpectedEnd`), or the word cannot be read as `T` (`BadWord`).
    pub fn parse<T: std::str::FromStr>(&mut self, what: &'static str) -> Result<T, WireError> {
        let word = self.word()?;
        word.parse().map_err(|_| WireError::BadWord {
            what,
            word: word.to_string(),
        })
    }

    /// Takes the next word as a string (the inverse of `Writer::text`)
    ///
    /// # Errors
    ///
    /// If no word is left (`UnexpectedEnd`).
    pub fn text(&mut self) -> Result<String, WireError> {
        self.word().map(str::to_string)
    }

    /// Checks that no words are left
    ///
    /// # Errors
    ///
    /// If words are left over (`TrailingWords`).
    pub fn end(&self) -> Result<(), WireError> {
        match self.words.len() - self.pos {
            0 => Ok(()),
            n => Err(WireError::TrailingWords(n)),
        }
    }
}

/// A value that can be written as one line of text and read back.
///
/// The contract: `decode` reads the words `encode` wrote, in the same order, and `decode(encode(x)) == x`.
/// The format must not change between versions, because it is exchanged over networks and saves.
pub trait Wire: Sized {
    /// Writes the words
    fn encode(&self, w: &mut Writer);
    /// Reads the words
    ///
    /// # Errors
    ///
    /// Returns the error of [`Reader`] when a word is missing or cannot be read.
    fn decode(r: &mut Reader) -> Result<Self, WireError>;

    /// Converts the value to one line of text
    fn to_line(&self) -> String {
        let mut w = Writer::new();
        self.encode(&mut w);
        w.finish()
    }

    /// Reads the value back from one line of text. Leftover words are an error
    ///
    /// # Errors
    ///
    /// If the line cannot be split, or a word is missing, unreadable or left over (see the cases of `WireError`).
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
        let len: usize = r.parse(pick!("an element count", "要素数"))?;
        // 壊れた入力で巨大な確保をしないよう、容量は先取りしない
        let mut out = Vec::new();
        for _ in 0..len {
            out.push(T::decode(r)?);
        }
        Ok(out)
    }
}

impl<K: Wire + Ord, V: Wire> Wire for BTreeMap<K, V> {
    /// Writes the number of entries, then `key value` in ascending key order
    fn encode(&self, w: &mut Writer) {
        w.word(self.len());
        for (k, v) in self {
            k.encode(w);
            v.encode(w);
        }
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        let len: usize = r.parse(pick!("an element count", "要素数"))?;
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
    /// Writes the number of elements, then the elements in ascending order
    fn encode(&self, w: &mut Writer) {
        w.word(self.len());
        for v in self {
            v.encode(w);
        }
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        let len: usize = r.parse(pick!("an element count", "要素数"))?;
        let mut out = BTreeSet::new();
        for _ in 0..len {
            out.insert(T::decode(r)?);
        }
        Ok(out)
    }
}

impl<T: Wire, const N: usize> Wire for [T; N] {
    /// The length is fixed by the type, so only the elements are written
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

/// A type that can compute the difference between an old and a new state, and apply it to the old one to get
/// the new one.
///
/// The contract: after `old.apply(&Diff::diff(&old, &new))`, `old == new`.
/// When nothing changed, `diff` returns `None`.
pub trait Diff: Sized {
    /// The type of a difference
    type Delta: Clone + fmt::Debug;
    /// The difference from `old` to `new`, or `None` if nothing changed
    fn diff(old: &Self, new: &Self) -> Option<Self::Delta>;
    /// Advances the state by applying a difference
    fn apply(&mut self, delta: &Self::Delta);
}
