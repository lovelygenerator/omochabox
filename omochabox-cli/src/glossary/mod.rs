//! 用語集: カタログの用語と、文書の用語集の表(`| 日本語 | 識別子 | 説明 |`)を1つにまとめ、
//! 文書の中の用語に説明へのリンクを付ける([`Glossary::annotate`])。

use crate::catalog::{Mechanic, Term, CATALOG};

mod annotate;
mod table;

/// 用語集の1語。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    /// 名前
    pub name: String,
    /// 別名(同じ説明へリンクする)
    pub aliases: Vec<String>,
    /// コードの識別子(なければ空)
    pub ident: String,
    /// 意味
    pub meaning: String,
    /// 出どころ(カタログの項目の識別子か、読んだ文書のパス)
    pub source: String,
}

impl Entry {
    /// カタログの項目 `m` の用語。
    fn of_term(t: &Term, m: &Mechanic) -> Entry {
        Entry {
            name: t.name.to_string(),
            aliases: owned(t.aliases),
            ident: t.ident.to_string(),
            meaning: t.meaning.to_string(),
            source: m.id.to_string(),
        }
    }

    /// カタログの項目そのもの(名前と一言の説明)。
    fn of_mechanic(m: &Mechanic) -> Entry {
        Entry {
            name: m.name.to_string(),
            aliases: owned(m.aliases),
            ident: String::new(),
            meaning: format!("{}(カタログの {})", m.summary, m.id),
            source: m.id.to_string(),
        }
    }

    /// 文書の中での飛び先の名前(`用語-<名前>`)
    pub fn anchor(&self) -> String {
        format!("用語-{}", self.name)
    }
}

/// 用語集。同じ名前は先に足したほうを使う(文書の用語集をカタログより先に読めば、そちらが勝つ)。
#[derive(Clone, Default, Debug)]
pub struct Glossary {
    entries: Vec<Entry>,
}

/// 生成した用語の節の始まりと終わりの印(もう一度付け直すとき、この間を置き換える)。
pub const BEGIN: &str = "<!-- omochabox:terms -->";
/// 生成した用語の節の終わりの印
pub const END: &str = "<!-- /omochabox:terms -->";

impl Glossary {
    /// 空の用語集
    pub fn new() -> Self {
        Self::default()
    }

    /// カタログの用語だけの用語集
    pub fn builtin() -> Self {
        let mut g = Self::new();
        g.add_builtin();
        g
    }

    /// カタログの項目の名前と用語を足す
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

    /// 1語を足す(同じ名前がもうあれば足さない)。
    pub fn add(&mut self, entry: Entry) {
        if self.get(&entry.name).is_none() {
            self.entries.push(entry);
        }
    }

    /// Markdown の用語集の表(見出しの行が `| 日本語 | 識別子 | 説明 |` か `| 用語 | 識別子 | 説明 |`)を読んで足す。
    /// 日本語の欄の `A(B)` や `A / B` は、A を名前、B を別名にする。足した語の数を返す。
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

    /// 名前で引く
    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// 全部の語(足した順)
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// 文書の中の用語に、説明へのリンクを付け、末尾に用語の節を付ける(wiki の用語リンクと同じ考え方)。
    ///
    /// - 各語の最初の出現だけをリンクにする(`all` なら全部)。長い語から先に当てる
    /// - コードブロック・行内のコード・見出し・既にあるリンクの中は変えない
    /// - 末尾の用語の節は [`BEGIN`] と [`END`] の印で囲む。もう一度付けると、リンクはそのままで節だけを作り直す
    pub fn annotate(&self, text: &str, all: bool) -> String {
        annotate::annotate(&self.entries, text, all)
    }
}

fn owned(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}
