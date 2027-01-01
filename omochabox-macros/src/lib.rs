//! The rule-declaration macro for omochabox (use it through `omochabox::rules`). `#[rules]` collects the
//! `#[rule(...)]` functions in an inline module and generates the `Command` enum and a `Rules` type that
//! implements `omochabox::RuleSet` (dispatch, the ordered step rules, and reading and writing commands as
//! one line of text). Signatures that break the conventions are compile errors.
//! The rest of the documentation is in Japanese.
//!
//! ルール宣言マクロ。
//!
//! ```ignore
//! #[omochabox::rules]
//! pub mod rules {
//!     use super::*;
//!
//!     #[rule(command)]
//!     pub fn take_damage(state: GameState, amount: u32) -> Outcome { ... }
//!
//!     #[rule(on_step, order = 2)]
//!     pub fn tick_turn(state: GameState) -> Outcome { ... }
//! }
//! ```
//!
//! `#[rules]` はモジュールの中の `#[rule(...)]` 付き関数を集め、次を生成する:
//! - `Command`  : `command` ルールの引数を持つ enum
//! - `Rules`    : ルール集合の型。`omochabox::RuleSet` を実装し、利用者も外周もこれ越しに使う
//!   - `Rules::handle`: `Command` を対応するルール関数へ振り分ける
//!   - `Rules::ON_STEP`: `on_step` ルールを `order` 順に並べた表(`Rules::step` で1ステップ進める)
//!   - `Rules::COMMANDS`: コマンドの名前と引数名の表(CLI・ドキュメント・テスト用)
//!   - `Rules::parse_command` / `parse_line`: 文字列から `Command` を作る
//!   - `Rules::format_command`: `Command` を `<名前> <引数>...` の1行にする(`parse_line` の逆)
//!
//! `#[rule(step_when)] fn(&State) -> bool` を1つ宣言すると、`on_step` ルールはそれが偽の間は何もしない
//! (状態を変えずイベントも出さない。ルール1つごとに、その時点の状態で調べる)。条件によらず動かす
//! ルールには `#[rule(on_step, order = N, always)]` を付ける。
//!
//! `#[rule(guard)] fn(&State, &Command) -> Option<Event>` を1つ宣言すると、`Rules::handle` は
//! 全部のコマンド(仕込みも含む)の前にそれを呼び、`Some(イベント)` なら状態を変えずにそのイベント1つを返す
//! (決着の後・局面の違うコマンドを無視する、などの共通の判定。各コマンドに同じ `if` を書かない)。
//!
//! モジュールに自由関数(`rules::handle` など)は作らない。呼ぶときは `use omochabox::RuleSet;` を書く。
//!
//! 生成コードは `::omochabox::rule` の型を使う。`omochabox` を別名で依存に入れた場合や、
//! 再公開したクレートから使う場合は `#[rules(crate = path::to::omochabox)]` で指定する。
//!
//! 制約: プロシージャルマクロは別ファイルのモジュールを読めないため、
//! `#[rules]` は `mod name { ... }` のインラインモジュールに付ける。

#![warn(missing_docs)]
// 公開 API の `Result` と panic の条件をドキュメントに書く(crates.io の公開に向けて)
#![warn(clippy::missing_errors_doc, clippy::missing_panics_doc)]
// 1関数 100 行まで(読める大きさに保つ)
#![warn(clippy::too_many_lines)]

use proc_macro::TokenStream;
use syn::{parse_macro_input, ItemMod};

mod arg_derive;
mod rules_macro;
#[cfg(test)]
mod tests;

/// ルール宣言のモジュールから `Command` とルール集合の型 `Rules`(`RuleSet` の実装)を生成する。
/// 詳しくはクレートの説明を参照。`#[rules(crate = path)]` で生成コードの参照先を変えられる。
#[proc_macro_attribute]
pub fn rules(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut krate: syn::Path = syn::parse_quote!(::omochabox);
    let parser = syn::meta::parser(|meta| {
        if meta.path.is_ident("crate") {
            krate = meta.value()?.parse()?;
            Ok(())
        } else {
            Err(meta.error("未知の指定です。使えるのは crate = <omochabox へのパス>"))
        }
    });
    parse_macro_input!(attr with parser);
    let module = parse_macro_input!(item as ItemMod);
    match rules_macro::expand(module, &krate) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// 台本の引数にする列挙(単位の列挙子だけ)と、接頭辞つきの番号(`u3` など)に、名前での読み書きを生成する。
///
/// **列挙**で生成するもの: `FromStr`(`Err = ParseKeyError`)・`Display`・`Debug`(どちらも台本の名前)・トレイト `omochabox::Arg` の実装
/// (全列挙子の `ALL`(宣言順)と名前を返す `arg_name()`)。名前の既定は列挙子名の snake_case
/// (`IceMage` → `ice_mage`)。メソッドを型に直接足さないので、型の `name()` などとはぶつからない。
///
/// ```ignore
/// use omochabox::Arg;   // ALL・arg_name を使うとき
///
/// #[derive(Clone, Copy, PartialEq, Eq, Arg)]
/// #[arg(what = "難易度")]          // 読めなかったときの説明(既定は型名)
/// pub enum Difficulty {
///     Casual,
///     #[arg(name = "hard")]        // 台本での名前を変える
///     Veteran,
/// }
/// ```
///
/// 列挙子には `#[arg(alias = "…")]` で別名(読むときだけ受け付ける名前。書き出しは `name`)を足せる(複数可)。
///
/// 値を1つ包む列挙子(`Seat(Seat)`)も書ける。読み書きは中身の型の `FromStr` / `Display` で、
/// 読むときは列挙子の名前・別名を先に見て、合わなければ値を包む列挙子を宣言の順に試す。
/// 全部の値を並べられないので、このときは `omochabox::Arg`(`ALL`・`arg_name`)を実装しない。
///
/// ```ignore
/// #[derive(Clone, Copy, PartialEq, Eq, Arg)]
/// #[arg(what = "役割")]
/// pub enum Role {
///     Spectator,  // spectator
///     Seat(Seat), // p1 など(Seat の表記)
/// }
/// ```
///
/// **番号**(符号なし整数を1つ持つタプル構造体)には `#[arg(prefix = "u")]` を付ける。生成するのは
/// `FromStr`(`u3` と `3` のどちらも読む。先頭の 0 は読まない)・`Display` と `Debug`(`u3`)。
/// 値の一覧がないので `omochabox::Arg` は実装しない。内部の値と表記をずらすときは `offset = 1`
/// (内部 0 が `p1`)、表記の番号の範囲は `min = 1` / `max = 定数`(含む。既定の `min` は `offset`)。
///
/// ```ignore
/// #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Arg)]
/// #[arg(prefix = "p", offset = 1, max = MAX_PLAYERS, what = "席")]
/// pub struct Seat(u8); // 内部 0〜5 を p1〜p6 で読み書きする
/// ```
///
/// ```ignore
/// #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Arg)]
/// #[arg(prefix = "u", what = "ユニット")]
/// pub struct UnitId(pub u32);
/// ```
///
/// 生成コードは `::omochabox::rule::ParseKeyError` を参照する。別名で使うときは
/// `#[arg(crate = path::to::omochabox)]`。
#[proc_macro_derive(Arg, attributes(arg))]
pub fn derive_arg(item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as syn::DeriveInput);
    match arg_derive::expand(input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
