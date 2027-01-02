//! The glossary: combines the terms of the catalog with the glossary tables of documents (`| 日本語 | 識別子 | 説明 |`), and
//! links the terms in a document to their descriptions ([`Glossary::annotate`]).

use crate::catalog::{Mechanic, Term, CATALOG};

mod annotate;
mod table;

/// A term of a glossary.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    /// The name
    pub name: String,
    /// Aliases (linked to the same description)
    pub aliases: Vec<String>,
    /// The identifier in code (empty if there is none)
    pub ident: String,
    /// The meaning
    pub meaning: String,
    /// Where it comes from (the identifier of a catalog entry, or the path of the document it was read from)
    pub source: String,
}

impl Entry {
    /// A term of the catalog entry `m`.
    fn of_term(t: &Term, m: &Mechanic) -> Entry {
        Entry {
            name: t.name.to_string(),
            aliases: owned(t.aliases),
            ident: t.ident.to_string(),
            meaning: t.meaning.to_string(),
            source: m.id.to_string(),
        }
    }

    /// A catalog entry itself (its name and one-line description).
    fn of_mechanic(m: &Mechanic) -> Entry {
        Entry {
            name: m.name.to_string(),
            aliases: owned(m.aliases),
            ident: String::new(),
            meaning: format!("{}(カタログの {})", m.summary, m.id),
            source: m.id.to_string(),
        }
    }

    /// The name of its anchor in a document (`用語-<name>`)
    pub fn anchor(&self) -> String {
        format!("用語-{}", self.name)
    }
}

/// A glossary. For the same name, the term added first wins (read your documents before the catalog to let them win).
#[derive(Clone, Default, Debug)]
pub struct Glossary {
    entries: Vec<Entry>,
}

/// The mark at the start of a generated section of terms (the section between the marks is replaced the next time).
pub const BEGIN: &str = "<!-- omochabox:terms -->";
/// The mark at the end of a generated section of terms
pub const END: &str = "<!-- /omochabox:terms -->";

impl Glossary {
    /// An empty glossary
    pub fn new() -> Self {
        Self::default()
    }

    /// A glossary with only the terms of the catalog
    pub fn builtin() -> Self {
        let mut g = Self::new();
        g.add_builtin();
        g
    }

    /// Adds the names of the catalog entries and their terms
    pub fn add_builtin(&mut self) {
        // 用語(識別子つき)を先に、項目の名前を後に足す(同じ名前なら用語が勝つ)
        for m in CATALOG {
            for t in m.terms {
                self.add(Entry::of_term(t, m));
            }
        }
        for m in CATALOG {
            self.add(Entry::of_mechanic(m));
        }
    }

    /// Adds a term (not if there is already one with the same name).
    pub fn add(&mut self, entry: Entry) {
        if self.get(&entry.name).is_none() {
            self.entries.push(entry);
        }
    }

    /// Reads and adds the glossary tables of a Markdown document (the header row is `| 日本語 | 識別子 | 説明 |` or
    /// `| 用語 | 識別子 | 説明 |`). In the first column, `A(B)` and `A / B` give the name A and the alias B. Returns the
    /// number of terms added.
    pub fn add_markdown(&mut self, text: &str, source: &str) -> usize {
        let before = self.entries.len();
        for row in table::glossary_rows(crate::without_bom(text)) {
            self.add(Entry {
                name: row.name,
                aliases: row.aliases,
                ident: row.ident,
                meaning: row.meaning,
                source: source.to_string(),
            });
        }
        self.entries.len() - before
    }

    /// Looks up a term by name
    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// Every term, in the order added
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Links the terms in a document to their descriptions and adds a section of terms at the end (like term links in a wiki).
    ///
    /// - Only the first occurrence of each term is linked (all of them with `all`). Longer words are matched first
    /// - Code blocks, inline code, headings and existing links are left alone
    /// - The section at the end is enclosed in the marks [`BEGIN`] and [`END`]. Running it again keeps the links and only
    ///   rebuilds the section
    pub fn annotate(&self, text: &str, all: bool) -> String {
        annotate::annotate(&self.entries, text, all)
    }
}

fn owned(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}
