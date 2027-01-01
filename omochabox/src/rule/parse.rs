//! 1行の書式(台本・通信)の読み書きと、その失敗。

use std::fmt;
use std::str::FromStr;

/// 文字列からドメインの値(種族・状態異常の種類など)を作れなかった。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseKeyError {
    /// 何を読もうとしたか(「種族」など)
    pub what: &'static str,
    /// 読めなかった入力
    pub input: String,
}

impl fmt::Display for ParseKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}「{}」は不明です", self.what, self.input)
    }
}

impl std::error::Error for ParseKeyError {}

/// 文字列からコマンドを作れなかった。
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum ParseCommandError {
    /// その名前のコマンドはない
    UnknownCommand(String),
    /// 引数の数が合わない
    WrongArgCount {
        /// コマンド名
        command: &'static str,
        /// 期待する引数の数
        expected: usize,
        /// 実際に渡された数
        got: usize,
    },
    /// 引数を読めなかった
    BadArg {
        /// コマンド名
        command: &'static str,
        /// 引数名
        param: &'static str,
        /// 渡された文字列
        value: String,
        /// 読めなかった理由
        reason: String,
    },
    /// 1行を語に区切れなかった(`parse_line`。引用符が閉じていないなど)
    BadLine(SplitLineError),
    /// 空の行(`parse_line`)
    EmptyLine,
}

impl fmt::Display for ParseCommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseCommandError::UnknownCommand(name) => write!(f, "コマンド「{name}」は不明です"),
            ParseCommandError::WrongArgCount {
                command,
                expected,
                got,
            } => write!(
                f,
                "{command} の引数は{expected}個ですが、{got}個渡されました"
            ),
            ParseCommandError::BadArg {
                command,
                param,
                value,
                reason,
            } => write!(
                f,
                "{command} の引数 {param} に「{value}」は使えません({reason})"
            ),
            ParseCommandError::BadLine(e) => write!(f, "行を区切れません({e})"),
            ParseCommandError::EmptyLine => f.write_str("空の行です"),
        }
    }
}

impl std::error::Error for ParseCommandError {}

/// コマンド引数1つを文字列から読む。
/// `#[rules]` が生成するコードが使う。利用者が直接使うものではない。
#[doc(hidden)]
pub fn parse_arg<T>(
    command: &'static str,
    param: &'static str,
    value: &str,
) -> Result<T, ParseCommandError>
where
    T: FromStr,
    T::Err: fmt::Display,
{
    value
        .parse::<T>()
        .map_err(|error| ParseCommandError::BadArg {
            command,
            param,
            value: value.to_string(),
            reason: error.to_string(),
        })
}

/// コマンド引数1つを、1行の書式(台本・通信)に書く形にする。`split_line` の逆。
/// 空・空白・`"`・`\\`・`#` を含むときだけ `"…"` で囲み、`"` と `\\` は `\\` でエスケープする。
/// 改行は `\n` / `\r` と書く(改行を含む引数も1行に収まる)。
pub fn quote_arg(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    push_quoted(&mut out, value);
    out
}

/// [`quote_arg`] の結果を `out` の後ろに足す。
pub(crate) fn push_quoted(out: &mut String, value: &str) {
    let needs_quote = value.is_empty()
        || value
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | '\\' | '#'));
    if !needs_quote {
        out.push_str(value);
        return;
    }
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// 1行を空白で区切る。`"…"` の中は1つの語として読み、`\\"`・`\\\\`・`\n`・`\r` を戻す。
/// 引用符の外の `#` 以降はコメントとして捨てる。`quote_arg` の逆。
///
/// # Errors
///
/// 引用符が閉じていない(`UnclosedQuote`)、`\\` の後が `"` / `\\` / `n` / `r` でない(`BadEscape`)、
/// 引用符と他の文字が空白なしでつながっている(`JoinedQuote`)とき。
pub fn split_line(line: &str) -> Result<Vec<String>, SplitLineError> {
    let words = Words::split(line)?;
    Ok((0..words.len())
        .filter_map(|i| words.get(i))
        .map(str::to_string)
        .collect())
}

/// 1行を区切った語。語ごとに確保せず、1本の文字列と区切りの位置で持つ(大きな状態の読み戻し用)。
#[derive(Debug, Default)]
pub(crate) struct Words {
    /// 引用符を外した語をつなげたもの
    text: String,
    /// 語ごとの終わりの位置(`text` の中)
    ends: Vec<usize>,
}

impl Words {
    /// [`split_line`] の本体。
    pub(crate) fn split(line: &str) -> Result<Self, SplitLineError> {
        let mut words = Words::default();
        let mut rest = line;
        loop {
            rest = rest.trim_start();
            if rest.is_empty() || rest.starts_with('#') {
                return Ok(words);
            }
            rest = match rest.strip_prefix('"') {
                Some(quoted) => words.push_quoted(quoted)?,
                None => {
                    let end = rest
                        .find(|c: char| c.is_whitespace() || matches!(c, '#' | '"'))
                        .unwrap_or(rest.len());
                    let (word, after) = rest.split_at(end);
                    if after.starts_with('"') {
                        return Err(SplitLineError::JoinedQuote);
                    }
                    words.text.push_str(word);
                    after
                }
            };
            words.ends.push(words.text.len());
        }
    }

    /// 開きの引用符の後ろから語を1つ読み、閉じの引用符の後ろを返す。
    fn push_quoted<'l>(&mut self, mut rest: &'l str) -> Result<&'l str, SplitLineError> {
        loop {
            let at = rest
                .find(['"', '\\'])
                .ok_or(SplitLineError::UnclosedQuote)?;
            self.text.push_str(&rest[..at]);
            let after = &rest[at + 1..];
            if rest[at..].starts_with('"') {
                return if after.starts_with(|c: char| !c.is_whitespace() && c != '#') {
                    Err(SplitLineError::JoinedQuote)
                } else {
                    Ok(after)
                };
            }
            let escaped = after.chars().next().ok_or(SplitLineError::UnclosedQuote)?;
            self.text.push(match escaped {
                '"' | '\\' => escaped,
                'n' => '\n',
                'r' => '\r',
                other => return Err(SplitLineError::BadEscape(other)),
            });
            rest = &after[escaped.len_utf8()..];
        }
    }

    /// 語の数
    pub(crate) fn len(&self) -> usize {
        self.ends.len()
    }

    /// `i` 番目の語
    pub(crate) fn get(&self, i: usize) -> Option<&str> {
        let end = *self.ends.get(i)?;
        let start = match i {
            0 => 0,
            _ => self.ends[i - 1],
        };
        Some(&self.text[start..end])
    }
}

/// `split_line` で行を区切れなかった。
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum SplitLineError {
    /// `"` が閉じていない。
    UnclosedQuote,
    /// `\\` の後に `"` / `\\` / `n` / `r` 以外が来た。
    BadEscape(char),
    /// 引用符と他の文字が空白なしでつながっている(例: `a"b"`)。
    JoinedQuote,
}

impl fmt::Display for SplitLineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SplitLineError::UnclosedQuote => write!(f, "引用符 \" が閉じていません"),
            SplitLineError::BadEscape(c) => {
                write!(
                    f,
                    "引用符の中の \\{c} は使えません(\\\" と \\\\ と \\n と \\r のみ)"
                )
            }
            SplitLineError::JoinedQuote => {
                write!(f, "引用符の前後は空白で区切ってください")
            }
        }
    }
}

impl std::error::Error for SplitLineError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 普通の語は引用符で囲まない() {
        assert_eq!(quote_arg("u3"), "u3");
        assert_eq!(quote_arg("-10"), "-10");
    }

    #[test]
    fn 空白や記号を含む語は引用符で囲みエスケープする() {
        assert_eq!(quote_arg(""), r#""""#);
        assert_eq!(quote_arg("赤 チーム"), r#""赤 チーム""#);
        assert_eq!(quote_arg(r#"a"b\c"#), r#""a\"b\\c""#);
        assert_eq!(quote_arg("#1"), r##""#1""##);
    }

    #[test]
    fn 改行を含む語も1行に収まる() {
        assert_eq!(quote_arg("a\r\nb"), r#""a\r\nb""#);
        assert_eq!(split_line(r#"say "a\r\nb""#).unwrap(), ["say", "a\r\nb"]);
        // 引用符の中の生の改行も、これまでどおり読める
        assert_eq!(split_line("say \"a\nb\"").unwrap(), ["say", "a\nb"]);
    }

    #[test]
    fn 行を空白で区切り引用符の中は1語として読む() {
        assert_eq!(
            split_line(r#"  say  "hello world"  u1 # コメント"#).unwrap(),
            vec!["say", "hello world", "u1"]
        );
        assert_eq!(split_line(r#"x "a # b""#).unwrap(), vec!["x", "a # b"]);
        assert_eq!(split_line("x#y").unwrap(), vec!["x"]);
        assert!(split_line("   # だけ").unwrap().is_empty());
    }

    #[test]
    fn 区切れない行はエラーになる() {
        assert_eq!(
            split_line(r#"say "abc"#),
            Err(SplitLineError::UnclosedQuote)
        );
        assert_eq!(
            split_line(r#"say "a\tb""#),
            Err(SplitLineError::BadEscape('t'))
        );
        assert_eq!(split_line(r#"say a"b""#), Err(SplitLineError::JoinedQuote));
        assert_eq!(split_line(r#"say "a"b"#), Err(SplitLineError::JoinedQuote));
    }

    #[test]
    fn 引用符に囲んだ語は区切り直すと元に戻る() {
        let words = [
            "",
            " ",
            "a b",
            r#"""#,
            r"\",
            r#"\""#,
            "#",
            "a#b",
            "日本 語",
            "\t改\n行",
        ];
        let line = words.map(quote_arg).join(" ");
        assert_eq!(split_line(&line).unwrap(), words);
    }
}
