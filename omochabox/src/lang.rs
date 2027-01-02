//! The language of messages ([`Lang`]).

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

/// The language of the messages made by the crates of omochabox: errors, the frame of the log (`line 3`, `■ finished`),
/// the usage of the CLI, and the messages and tables of the testing helpers.
///
/// It is English unless the environment variable `OMOCHABOX_LANG` starts with `ja`. The variable is read once, the first
/// time a message is made. A program without environment variables (such as a page in a browser) can choose with
/// [`Lang::set`].
///
/// The language never changes the result of a rule, and the machine-readable log (`jsonl`) keeps the same names. Compile
/// errors and these documents are always in English. The wording of your game is yours, and is not affected.
///
/// ```
/// use omochabox::{split_line, Lang};
///
/// let e = split_line("say \"hello").unwrap_err();
/// assert_eq!(Lang::En.scope(|| e.to_string()), "unclosed quote \"");
/// assert_eq!(Lang::Ja.scope(|| e.to_string()), "引用符 \" が閉じていません");
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Lang {
    /// English (the default)
    En,
    /// Japanese
    Ja,
}

/// まだ決めていない
const UNSET: u8 = 0;
/// 全体の言葉(`UNSET` なら、最初に使うときに環境変数から決める)
static CURRENT: AtomicU8 = AtomicU8::new(UNSET);

thread_local! {
    /// `Lang::scope` の間だけの言葉
    static SCOPED: Cell<Option<Lang>> = const { Cell::new(None) };
}

impl Lang {
    /// The language in use now.
    pub fn current() -> Lang {
        if let Some(lang) = SCOPED.with(Cell::get) {
            return lang;
        }
        match CURRENT.load(Ordering::Relaxed) {
            UNSET => {
                let lang = Lang::from_value(std::env::var("OMOCHABOX_LANG").ok().as_deref());
                lang.set();
                lang
            }
            n if n == Lang::Ja.code() => Lang::Ja,
            _ => Lang::En,
        }
    }

    /// Uses this language from now on in the whole program, whatever the environment variable says.
    pub fn set(self) {
        CURRENT.store(self.code(), Ordering::Relaxed);
    }

    /// Uses this language while `f` runs, only on this thread. Useful in tests that compare messages.
    pub fn scope<T>(self, f: impl FnOnce() -> T) -> T {
        // `f` が panic しても元に戻す
        struct Restore(Option<Lang>);
        impl Drop for Restore {
            fn drop(&mut self) {
                SCOPED.with(|s| s.set(self.0));
            }
        }
        let _restore = Restore(SCOPED.with(|s| s.replace(Some(self))));
        f()
    }

    fn code(self) -> u8 {
        match self {
            Lang::En => 1,
            Lang::Ja => 2,
        }
    }

    /// 環境変数の値から決める(`ja`・`ja_JP.UTF-8`・`JA` など)
    fn from_value(value: Option<&str>) -> Lang {
        let head = value.and_then(|v| v.trim().get(..2));
        match head {
            Some(head) if head.eq_ignore_ascii_case("ja") => Lang::Ja,
            _ => Lang::En,
        }
    }
}

/// 言葉に合わせた文を作る(書式は `format!` と同じ)。omochabox のクレートの中だけで使う。
#[doc(hidden)]
#[macro_export]
macro_rules! __tr {
    ($en:literal, $ja:literal $(, $arg:expr)* $(,)?) => {
        match $crate::Lang::current() {
            $crate::Lang::Ja => ::std::format!($ja $(, $arg)*),
            _ => ::std::format!($en $(, $arg)*),
        }
    };
}

/// 言葉に合わせた固定の文を選ぶ。omochabox のクレートの中だけで使う。
#[doc(hidden)]
#[macro_export]
macro_rules! __pick {
    ($en:literal, $ja:literal $(,)?) => {
        match $crate::Lang::current() {
            $crate::Lang::Ja => $ja,
            _ => $en,
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 環境変数がjaで始まるときだけ日本語() {
        for v in ["ja", "JA", "ja_JP.UTF-8", " ja "] {
            assert_eq!(Lang::from_value(Some(v)), Lang::Ja, "{v}");
        }
        for v in [None, Some(""), Some("j"), Some("en"), Some("日本語")] {
            assert_eq!(Lang::from_value(v), Lang::En, "{v:?}");
        }
    }

    #[test]
    fn scopeは入れ子にでき_panicしても元に戻る() {
        Lang::Ja.scope(|| {
            assert_eq!(Lang::En.scope(Lang::current), Lang::En);
            let caught = std::panic::catch_unwind(|| Lang::En.scope(|| panic!("止める")));
            assert!(caught.is_err());
            assert_eq!(Lang::current(), Lang::Ja);
        });
    }
}
