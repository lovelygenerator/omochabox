//! Markdown の用語集の表(`| 日本語 | 識別子 | 説明 |` か `| 用語 | 識別子 | 説明 |`)の読み取り。

/// 表の1行から読んだ用語。
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Row {
    pub(super) name: String,
    pub(super) aliases: Vec<String>,
    pub(super) ident: String,
    pub(super) meaning: String,
}

/// 文書の中の用語集の表の行(表の順)。見出しが用語集の形でない表は読まない。
pub(super) fn glossary_rows(text: &str) -> Vec<Row> {
    let mut in_table = false;
    let mut rows = Vec::new();
    for line in text.lines() {
        let Some(cells) = table_cells(line) else {
            in_table = false;
            continue;
        };
        if is_glossary_header(&cells) {
            in_table = true;
            continue;
        }
        if !in_table || is_separator(&cells) {
            continue;
        }
        // 名前のない行と、`(各ゲームの用語)` のような注記の行は読まない
        if cells.len() < 3 || cells[0].is_empty() || cells[0].starts_with('(') {
            continue;
        }
        let Some((name, aliases)) = split_names(&cells[0]) else {
            continue;
        };
        rows.push(Row {
            name,
            aliases,
            ident: cells[1].replace('`', ""),
            meaning: cells[2].clone(),
        });
    }
    rows
}

fn is_glossary_header(cells: &[String]) -> bool {
    cells.len() >= 3
        && (cells[0] == "日本語" || cells[0] == "用語")
        && cells[1] == "識別子"
        && cells[2] == "説明"
}

/// 見出しの下の区切りの行(`|---|:--|`)。
fn is_separator(cells: &[String]) -> bool {
    cells
        .iter()
        .all(|c| c.chars().all(|ch| ch == '-' || ch == ':'))
}

/// 表の1行なら欄の列(前後の `|` を除き、空白を詰める)。
fn table_cells(line: &str) -> Option<Vec<String>> {
    let t = line.trim();
    if !t.starts_with('|') || !t.ends_with('|') || t.len() < 2 {
        return None;
    }
    let inner = &t[1..t.len() - 1];
    // `\|` は欄の区切りにしない
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            cur.push('|');
            chars.next();
        } else if c == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    cells.push(cur.trim().to_string());
    Some(cells)
}

/// `A(B)`・`A(B)`・`A / B` を名前と別名に分ける。名前がなければ(`()` など)`None`。
fn split_names(cell: &str) -> Option<(String, Vec<String>)> {
    let mut parts = cell
        .split(" / ")
        .flat_map(|p| {
            let p = p.trim();
            for (open, close) in [('\u{FF08}', '\u{FF09}'), ('(', ')')] {
                if let (Some(a), true) = (p.find(open), p.ends_with(close)) {
                    let name = p[..a].trim().to_string();
                    let inner = p[a + open.len_utf8()..p.len() - close.len_utf8()]
                        .trim()
                        .to_string();
                    return vec![name, inner];
                }
            }
            vec![p.to_string()]
        })
        .filter(|p| !p.is_empty());
    let name = parts.next()?;
    Some((name, parts.collect()))
}
