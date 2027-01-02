//! ゲームを yomi だけで一から書く(方言 `rule` の `*.rule.yomi`)。
//!
//! 状態・イベント・コマンド・毎ステップのルール・決着・役割・入力待ち・文言を、1つのファイルで宣言する(書き方は README.md)。
//! 変換(`rule.yomi`)がふつうの yomi にし、[`Game`] がコンパイルして、宣言されたコマンドの一覧を読む。
//!
//! - ファイルをそのまま動かす: [`cli`](コマンド `omochabox-yomi`)、プログラムからは [`run`]
//! - Rust のテストで使う: [`rule_file!`](crate::rule_file) で型を作り、[`Rules`] をほかのルール集合と同じに使う。
//!   ランダムな操作列で確かめるのは [`fuzz`]
//!
//! ルールが実行時エラーになると、状態は変えずに [`Event::Stopped`] を出し、決着 `rule_error` になって、それからは
//! 動かない(panic しない)。[`run`] は理由を `Err` で返し、[`fuzz`] は再現手順つきで失敗にする。
//!
//! ```ignore
//! omochabox_yomi::rule_file!(pub Bomb, "bomb.rule.yomi");
//!
//! #[test]
//! fn 爆発した後は変わらない() {
//!     rule::fuzz::<Bomb>(-1..=9, |before, after, _| {
//!         let exploded = matches!(before.field("exploded"), Some(Value::Bool(true)));
//!         if exploded && before != after {
//!             return Err("爆発した後に状態が変わった".into());
//!         }
//!         Ok(())
//!     })
//!     .run();
//! }
//! ```

pub mod cli;
mod fuzz;
mod game;
mod rules;
mod run;

pub use fuzz::{fuzz, sound, AnyCommand};
pub use game::{lower, Game};
pub use rules::{Command, Event, Role, RuleFile, Rules, State, Text, STOPPED};
pub use run::{run, Failure, Run};

/// `*.rule.yomi` を読む型を作る。[`Rules`]・[`Text`]・[`fuzz`] の型引数に渡す。
///
/// パスは `include_str!` と同じく、書いたファイルから見た場所。最初に使うときにコンパイルし、警告があれば標準エラーに
/// 出す。コンパイルできなければ、誤りの一覧を出して panic する。
///
/// ```ignore
/// omochabox_yomi::rule_file!(pub Bomb, "bomb.rule.yomi");
/// ```
#[macro_export]
macro_rules! rule_file {
    ($(#[$meta:meta])* $vis:vis $name:ident, $path:literal) => {
        $(#[$meta])*
        $vis struct $name;

        impl $crate::rule::RuleFile for $name {
            fn with<T>(f: impl FnOnce(&$crate::rule::Game) -> T) -> T {
                static GAME: ::std::sync::OnceLock<$crate::rule::Game> = ::std::sync::OnceLock::new();
                f(GAME.get_or_init(|| $crate::rule::Game::embedded($path, include_str!($path))))
            }
        }
    };
}
