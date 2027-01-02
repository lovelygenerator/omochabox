//! メッセージの言葉。依存なしのクレートなので、`omochabox::Lang` と同じ決め方(`OMOCHABOX_LANG` が `ja` で始まれば
//! 日本語、ほかは英語)をここにも書く。

use std::sync::OnceLock;

/// 日本語で出すか(環境変数は最初の1回だけ読む)。
pub fn japanese() -> bool {
    static JAPANESE: OnceLock<bool> = OnceLock::new();
    *JAPANESE.get_or_init(|| {
        std::env::var("OMOCHABOX_LANG").is_ok_and(|v| {
            v.trim()
                .get(..2)
                .is_some_and(|head| head.eq_ignore_ascii_case("ja"))
        })
    })
}

/// 言葉に合わせた文を作る(書式は `format!` と同じ)。
macro_rules! tr {
    ($en:literal, $ja:literal $(, $arg:expr)* $(,)?) => {
        if $crate::lang::japanese() {
            format!($ja $(, $arg)*)
        } else {
            format!($en $(, $arg)*)
        }
    };
}

/// 言葉に合わせた固定の文を選ぶ。
macro_rules! pick {
    ($en:literal, $ja:literal $(,)?) => {
        if $crate::lang::japanese() {
            $ja
        } else {
            $en
        }
    };
}
pub(crate) use {pick, tr};
