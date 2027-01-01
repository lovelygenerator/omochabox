//! 人が読む表示(`--json` を付けないときの出力)。機械が読む形は [`crate::json`]。

use crate::catalog::{Kind, Mechanic};
use crate::glossary::Entry;

/// 一覧(1項目1行。足場には `*`)。
pub fn mechanics(ms: &[&Mechanic]) -> String {
    let width = ms.iter().map(|m| m.id.len()).max().unwrap_or(0);
    ms.iter()
        .map(|m| {
            let mark = if m.kind == Kind::Pattern { "*" } else { " " };
            format!(
                "{mark} {:width$}  [{}] {}: {}\n",
                m.id,
                m.kind.label(),
                m.name,
                m.summary
            )
        })
        .chain(std::iter::once(
            "(* は足場。pattern apply で生成できる)\n".to_string(),
        ))
        .collect()
}

/// 1項目の説明(ルール・用語・使う機能・見本・足場の引数)。
pub fn mechanic(m: &Mechanic) -> String {
    let mut s = format!(
        "{}  {}([{}])\n{}\n",
        m.id,
        m.name,
        m.kind.label(),
        m.summary
    );
    if !m.aliases.is_empty() {
        s += &format!("別名: {}\n", m.aliases.join("・"));
    }
    s += "\nルール:\n";
    for r in m.rules {
        s += &format!("  - {r}\n");
    }
    s += "\n用語:\n";
    for t in m.terms {
        s += &format!("  - {}(`{}`): {}\n", t.name, t.ident, t.meaning);
    }
    s += &format!("\n使う機能: {}\n", m.uses.join(", "));
    s += &format!("目的: {}\n", m.tags.join("・"));
    if !m.see.is_empty() {
        s += &format!("見本: {}\n", m.see.join(", "));
    }
    if !m.params.is_empty() {
        s += &format!(
            "\n足場: cargo omochabox pattern apply {} --name <名前> [--param 名=値]...\n",
            m.id
        );
        for p in m.params {
            s += &format!("  {}={}  {}\n", p.name, p.default, p.meaning);
        }
    }
    s
}

/// 用語集(1語1行)。
pub fn entries(es: &[Entry]) -> String {
    es.iter()
        .map(|e| {
            let ident = if e.ident.is_empty() {
                String::new()
            } else {
                format!("(`{}`)", e.ident)
            };
            format!("{}{ident}: {} [{}]\n", e.name, e.meaning, e.source)
        })
        .collect()
}
