//! 手書きの JSON の書き出し(機械が読む `--json` の出力。依存なし)。

use crate::catalog::{Mechanic, Term};
use crate::glossary::Entry;

/// JSON の文字列にする(引用符つき)。
pub fn string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn strings(items: &[&str]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|s| string(s))
            .collect::<Vec<_>>()
            .join(",")
    )
}

fn term(t: &Term) -> String {
    format!(
        "{{\"name\":{},\"aliases\":{},\"ident\":{},\"meaning\":{}}}",
        string(t.name),
        strings(t.aliases),
        string(t.ident),
        string(t.meaning)
    )
}

/// 項目の JSON(全部の欄)。
pub fn mechanic(m: &Mechanic) -> String {
    let params = m
        .params
        .iter()
        .map(|p| {
            format!(
                "{{\"name\":{},\"meaning\":{},\"default\":{}}}",
                string(p.name),
                string(p.meaning),
                string(p.default)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"id\":{},\"name\":{},\"aliases\":{},\"kind\":{},\"summary\":{},\"rules\":{},\"terms\":[{}],\"uses\":{},\"tags\":{},\"see\":{},\"params\":[{}],\"template\":{}}}",
        string(m.id),
        string(m.name),
        strings(m.aliases),
        string(m.kind.name()),
        string(m.summary),
        strings(m.rules),
        m.terms.iter().map(term).collect::<Vec<_>>().join(","),
        strings(m.uses),
        strings(m.tags),
        strings(m.see),
        params,
        m.has_template()
    )
}

/// 項目の列の JSON。
pub fn mechanics(ms: &[&Mechanic]) -> String {
    format!(
        "[{}]",
        ms.iter().map(|m| mechanic(m)).collect::<Vec<_>>().join(",")
    )
}

/// 用語集の JSON。
pub fn entries(es: &[Entry]) -> String {
    let items = es
        .iter()
        .map(|e| {
            let aliases: Vec<&str> = e.aliases.iter().map(String::as_str).collect();
            format!(
                "{{\"name\":{},\"aliases\":{},\"ident\":{},\"meaning\":{},\"source\":{}}}",
                string(&e.name),
                strings(&aliases),
                string(&e.ident),
                string(&e.meaning),
                string(&e.source)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("[{items}]")
}
