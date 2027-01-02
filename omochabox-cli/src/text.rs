//! Output for people to read (without `--json`). For machines, see [`crate::json`].

use crate::catalog::{Kind, Mechanic};
use crate::glossary::Entry;
use crate::lang::{pick, tr};

/// A list, one entry per line, with `*` for scaffolds.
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
            pick!(
                "(* scaffold: can be generated with pattern apply)\n",
                "(* は足場。pattern apply で生成できる)\n"
            )
            .to_string(),
        ))
        .collect()
}

/// The description of one entry (rules, terms, features used, samples and scaffold parameters).
pub fn mechanic(m: &Mechanic) -> String {
    let mut s = format!(
        "{}  {}([{}])\n{}\n",
        m.id,
        m.name,
        m.kind.label(),
        m.summary
    );
    if !m.aliases.is_empty() {
        s += &tr!(
            "aliases: {}\n",
            "別名: {}\n",
            m.aliases.join(pick!(", ", "・"))
        );
    }
    s += pick!("\nrules:\n", "\nルール:\n");
    for r in m.rules {
        s += &format!("  - {r}\n");
    }
    s += pick!("\nterms:\n", "\n用語:\n");
    for t in m.terms {
        s += &format!("  - {}(`{}`): {}\n", t.name, t.ident, t.meaning);
    }
    s += &tr!(
        "\nfeatures used: {}\n",
        "\n使う機能: {}\n",
        m.uses.join(", ")
    );
    s += &tr!(
        "purposes: {}\n",
        "目的: {}\n",
        m.tags.join(pick!(", ", "・"))
    );
    if !m.see.is_empty() {
        s += &tr!("samples: {}\n", "見本: {}\n", m.see.join(", "));
    }
    if !m.params.is_empty() {
        s += &tr!(
            "\nscaffold: cargo omochabox pattern apply {} --name <name> [--param name=value]...\n",
            "\n足場: cargo omochabox pattern apply {} --name <名前> [--param 名=値]...\n",
            m.id
        );
        for p in m.params {
            s += &format!("  {}={}  {}\n", p.name, p.default, p.meaning);
        }
    }
    s
}

/// A glossary, one term per line.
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
