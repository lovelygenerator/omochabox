//! カタログの検索。

use crate::catalog::{Mechanic, CATALOG};

/// 語(空白で区切った複数の語はどれも含むもの)に当てはまる項目を、当てはまりのよい順に返す。
///
/// 当てはまりは、識別子・名前・別名に一致(10)> 目的のタグ(5)> 用語の名前・別名(4)>
/// 一言の説明・ルールの説明・使う機能に含む(1)の合計。同じならカタログの順。
pub fn search(query: &str) -> Vec<&'static Mechanic> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return CATALOG.iter().collect();
    }
    let mut scored: Vec<(u32, usize, &'static Mechanic)> = CATALOG
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let mut total = 0;
            for w in &words {
                let s = score(m, w);
                if s == 0 {
                    return None;
                }
                total += s;
            }
            Some((total, i, m))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, m)| m).collect()
}

fn score(m: &Mechanic, w: &str) -> u32 {
    let has = |s: &str| s.to_lowercase().contains(w);
    let mut s = 0;
    if has(m.id) || has(m.name) || m.aliases.iter().any(|a| has(a)) {
        s += 10;
    }
    if m.tags.iter().any(|t| has(t)) {
        s += 5;
    }
    if m.terms
        .iter()
        .any(|t| has(t.name) || t.aliases.iter().any(|a| has(a)))
    {
        s += 4;
    }
    if has(m.summary) || m.rules.iter().any(|r| has(r)) || m.uses.iter().any(|u| has(u)) {
        s += 1;
    }
    s
}
