//! 生成する識別子の名前: 使える名前の判定と、表記の変換。

/// Rust の予約語(識別子にできない語)
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "abstract", "become", "box", "do", "final", "macro", "override", "priv",
    "try", "typeof", "unsized", "virtual", "yield",
];

/// 台本の組み込みの語(コマンド名にできない)
const SCRIPT_WORDS: &[&str] = &[
    "step", "turn", "show", "advance", "repeat", "def", "call", "end",
];

/// snake_case の識別子か(英小文字で始まり、英小文字・数字・`_`)。予約語と台本の語は除く。
pub fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
        && !KEYWORDS.contains(&s)
        && !SCRIPT_WORDS.contains(&s)
        && camel(s) != "Self" // `self_` などは列挙子にできない
}

/// snake_case を CamelCase にする(`closed_door` → `ClosedDoor`)。
pub fn camel(s: &str) -> String {
    s.split('_')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}
