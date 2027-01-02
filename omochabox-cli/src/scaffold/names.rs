//! Names of generated identifiers: checking whether a name can be used, and converting between styles.

/// The keywords of Rust (words that cannot be identifiers)
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "abstract", "become", "box", "do", "final", "macro", "override", "priv",
    "try", "typeof", "unsized", "virtual", "yield",
];

/// The built-in words of scripts (they cannot be command names)
const SCRIPT_WORDS: &[&str] = &[
    "step", "turn", "show", "advance", "repeat", "def", "call", "end",
];

/// Whether it is a snake_case identifier (starts with a lowercase letter; only lowercase letters, digits and `_`), and not
/// a keyword or a word of scripts.
pub fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
        && !KEYWORDS.contains(&s)
        && !SCRIPT_WORDS.contains(&s)
        && camel(s) != "Self" // `self_` などは列挙子にできない
}

/// Turns snake_case into CamelCase (`closed_door` → `ClosedDoor`).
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
