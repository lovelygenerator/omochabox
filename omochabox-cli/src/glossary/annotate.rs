//! 文書への用語リンク: 用語の出現をリンクにし、末尾に用語の節を付ける。

use super::{Entry, BEGIN, END};
use crate::without_bom;

/// [`super::Glossary::annotate`] の本体。
pub(super) fn annotate(entries: &[Entry], text: &str, all: bool) -> String {
    // 先頭の BOM は残し、1行目の判定(見出し・囲み)には含めない
    let (bom, text) = text.split_at(text.len() - without_bom(text).len());
    let body = strip_section(text);
    let mut linker = Linker::new(entries, &body, all);
    let mut out = bom.to_string();
    let mut fence: Option<Fence> = None;
    for line in body.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(open) = fence {
            if open.closed_by(trimmed) {
                fence = None;
            }
            out.push_str(line);
        } else if let Some(open) = Fence::open(trimmed) {
            fence = Some(open);
            out.push_str(line);
        } else if trimmed.starts_with('#') {
            // 見出しは変えない(コードブロックの中は上で飛ばした)
            out.push_str(line);
        } else {
            out.push_str(&linker.link_line(line));
        }
    }
    let listed = linker.linked();
    if listed.is_empty() {
        return out;
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&section(&listed));
    out
}

/// コードブロックの囲み(`` ``` `` か `~~~`)。閉じるのは、同じ記号が開いた数以上並ぶだけの行。
#[derive(Clone, Copy)]
struct Fence {
    mark: char,
    len: usize,
}

impl Fence {
    /// 行(先頭の空白を除いたもの)が囲みの始まりなら、その囲み。
    fn open(line: &str) -> Option<Fence> {
        let mark = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let rest = line.trim_start_matches(mark);
        let len = line.len() - rest.len();
        // `` ```x``` `` は1行のコードで、囲みではない
        (len >= 3 && !(mark == '`' && rest.contains('`'))).then_some(Fence { mark, len })
    }

    fn closed_by(self, line: &str) -> bool {
        let rest = line.trim_start_matches(self.mark);
        line.len() - rest.len() >= self.len && rest.trim().is_empty()
    }
}

/// 用語の出現をリンクに変える。どの語をもうリンクにしたかを覚えている。
struct Linker<'a> {
    entries: &'a [Entry],
    /// 当てる語(名前と別名)と、その語の `entries` での位置。長い語が先
    words: Vec<(&'a str, usize)>,
    /// `entries` の語ごとに、もうリンクにしたか
    used: Vec<bool>,
    /// 最初の出現だけでなく、全部の出現をリンクにするか
    all: bool,
}

impl<'a> Linker<'a> {
    fn new(entries: &'a [Entry], body: &str, all: bool) -> Self {
        let mut words: Vec<(&str, usize)> = Vec::new();
        for (i, e) in entries.iter().enumerate() {
            words.push((e.name.as_str(), i));
            words.extend(e.aliases.iter().map(|a| (a.as_str(), i)));
        }
        words.retain(|(w, _)| !w.is_empty());
        // 長い語から先に当てる(同じ長さなら用語集の順)
        words.sort_by(|a, b| {
            b.0.chars()
                .count()
                .cmp(&a.0.chars().count())
                .then(a.1.cmp(&b.1))
        });
        // 既にリンクしてある語は、出てきたことにする
        let used = entries
            .iter()
            .map(|e| body.contains(&format!("](#{})", e.anchor())))
            .collect();
        Linker {
            entries,
            words,
            used,
            all,
        }
    }

    /// リンクにした語(用語集の順)。
    fn linked(&self) -> Vec<&'a Entry> {
        self.entries
            .iter()
            .zip(&self.used)
            .filter(|(_, used)| **used)
            .map(|(e, _)| e)
            .collect()
    }

    /// 1行の、変えてよい部分(行内のコード・リンク・HTML のタグの外)の用語をリンクにする。
    fn link_line(&mut self, line: &str) -> String {
        segments(line)
            .into_iter()
            .map(|(protected, part)| {
                if protected {
                    part.to_string()
                } else {
                    self.link_text(part)
                }
            })
            .collect()
    }

    fn link_text(&mut self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(ch) = rest.chars().next() {
            let hit = self
                .words
                .iter()
                .find(|(w, _)| rest.starts_with(w))
                .copied();
            match hit {
                Some((word, i)) => {
                    if self.all || !self.used[i] {
                        self.used[i] = true;
                        out.push_str(&format!("[{word}](#{})", self.entries[i].anchor()));
                    } else {
                        out.push_str(word);
                    }
                    rest = &rest[word.len()..];
                }
                None => {
                    out.push(ch);
                    rest = &rest[ch.len_utf8()..];
                }
            }
        }
        out
    }
}

/// 末尾に付ける用語の節([`BEGIN`] と [`END`] の印で囲む)。
fn section(listed: &[&Entry]) -> String {
    let mut out = format!("{BEGIN}\n## 用語\n\n");
    for e in listed {
        out.push_str(&format!("- <a id=\"{}\"></a>**{}**", e.anchor(), e.name));
        if !e.ident.is_empty() {
            out.push_str(&format!("(`{}`)", e.ident));
        }
        out.push_str(&format!(": {}", e.meaning));
        if !e.aliases.is_empty() {
            out.push_str(&format!("(別名: {})", e.aliases.join("・")));
        }
        out.push('\n');
    }
    out.push_str(END);
    out.push('\n');
    out
}

/// 行を、変えない部分(行内のコード `…`・リンク `[…](…)`・HTML のタグ)と変えてよい部分に分ける。
fn segments(line: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let end = match bytes[i] {
            b'`' => line[i + 1..].find('`').map(|k| i + 1 + k + 1),
            b'[' => line[i..]
                .find("](")
                .and_then(|k| line[i + k..].find(')').map(|m| i + k + m + 1)),
            b'<' => line[i..].find('>').map(|k| i + k + 1),
            _ => None,
        };
        match end {
            Some(end) => {
                if start < i {
                    out.push((false, &line[start..i]));
                }
                out.push((true, &line[i..end]));
                i = end;
                start = end;
            }
            None => i += 1,
        }
    }
    if start < line.len() {
        out.push((false, &line[start..]));
    }
    out
}

/// 前に付けた用語の節を取り除く(印の前の空行も)。
fn strip_section(text: &str) -> String {
    match (text.find(BEGIN), text.find(END)) {
        (Some(a), Some(b)) if a < b => {
            let head = text[..a].trim_end_matches('\n');
            let tail = text[b + END.len()..].trim_start_matches('\n');
            let mut s = head.to_string();
            s.push('\n');
            if !tail.is_empty() {
                s.push('\n');
                s.push_str(tail);
            }
            s
        }
        _ => text.to_string(),
    }
}
