//! The rule-declaration macro for omochabox (use it through `omochabox::rules`). `#[rules]` collects the
//! `#[rule(...)]` functions in an inline module and generates the `Command` enum and a `Rules` type that
//! implements `omochabox::RuleSet` (dispatch, the ordered step rules, and reading and writing commands as
//! one line of text). Signatures that break the conventions are compile errors.
//! The rest of the documentation is in Japanese.
//!
//! The macros that declare rules. Use them through the `omochabox` crate.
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
//! `#[rules]` collects the functions marked with `#[rule(...)]` in the module and generates:
//! - `Command`: an enum that holds the arguments of the `command` rules
//! - `Rules`: the rule set type. It implements `omochabox::RuleSet`, and both your code and the outside work through it
//!   - `Rules::handle`: dispatches a `Command` to its rule function
//!   - `Rules::ON_STEP`: the table of `on_step` rules in `order` (`Rules::step` advances one step)
//!   - `Rules::COMMANDS`: the table of command and parameter names (for the CLI, documentation and tests)
//!   - `Rules::parse_command` / `parse_line`: make a `Command` from strings
//!   - `Rules::format_command`: writes a `Command` as one line, `<name> <arg>...` (the inverse of `parse_line`)
//!
//! With one `#[rule(step_when)] fn(&State) -> bool`, the `on_step` rules do nothing while it is false: they neither
//! change the state nor emit events. It is checked before each rule, against the state at that point. Mark a rule
//! that must run regardless with `#[rule(on_step, order = N, always)]`.
//!
//! With one `#[rule(guard)] fn(&State, &Command) -> Option<Event>`, `Rules::handle` calls it before every command,
//! staging commands included. If it returns `Some(event)`, the state stays the same and that one event is returned.
//! Use it for checks all commands share, such as ignoring commands after the end or in the wrong phase, instead of
//! repeating the same `if` in each command.
//!
//! No free functions (such as `rules::handle`) are added to the module. Callers write `use omochabox::RuleSet;`.
//!
//! Generated code uses the types in `::omochabox::rule`. If you depend on `omochabox` under another name, or use it
//! through a crate that re-exports it, name the path with `#[rules(crate = path::to::omochabox)]`.
//!
//! Limitation: procedural macros cannot read modules in other files, so put `#[rules]` on an inline module,
//! `mod name { ... }`.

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

/// Generates `Command` and the rule set type `Rules` (an implementation of `RuleSet`) from a module of rule
/// declarations. See the crate documentation for details. `#[rules(crate = path)]` changes the path that generated
/// code refers to.
#[proc_macro_attribute]
pub fn rules(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut krate: syn::Path = syn::parse_quote!(::omochabox);
    let parser = syn::meta::parser(|meta| {
        if meta.path.is_ident("crate") {
            krate = meta.value()?.parse()?;
            Ok(())
        } else {
            Err(meta.error("unknown option; expected crate = <path to omochabox>"))
        }
    });
    parse_macro_input!(attr with parser);
    let module = parse_macro_input!(item as ItemMod);
    match rules_macro::expand(module, &krate) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// Generates reading and writing by name for an enum used as a script argument, and for prefixed numbers such as
/// `u3`.
///
/// **For an enum** it generates `FromStr` (`Err = ParseKeyError`), `Display`, `Debug` (both use the script name) and
/// an implementation of the trait `omochabox::Arg` (`ALL`, every variant in declaration order, and `arg_name()`,
/// which returns the name). By default the name is the variant name in snake_case (`IceMage` → `ice_mage`). No
/// methods are added to the type itself, so nothing clashes with a `name()` of your own.
///
/// ```ignore
/// use omochabox::Arg;   // to use ALL and arg_name
///
/// #[derive(Clone, Copy, PartialEq, Eq, Arg)]
/// #[arg(what = "difficulty")]      // used when a value cannot be read (the type name by default)
/// pub enum Difficulty {
///     Casual,
///     #[arg(name = "hard")]        // changes the name used in scripts
///     Veteran,
/// }
/// ```
///
/// `#[arg(alias = "…")]` adds an alias to a variant: a name accepted only when reading (`name` is the one written).
/// You can add several.
///
/// A variant can also wrap one value (`Seat(Seat)`). It reads and writes with the `FromStr` / `Display` of the inner
/// type. When reading, the names and aliases of the variants are tried first, then the wrapping variants in
/// declaration order. Because its values cannot all be listed, such an enum does not implement `omochabox::Arg`
/// (`ALL` and `arg_name`).
///
/// ```ignore
/// #[derive(Clone, Copy, PartialEq, Eq, Arg)]
/// #[arg(what = "role")]
/// pub enum Role {
///     Spectator,  // spectator
///     Seat(Seat), // p1 and so on (as Seat is written)
/// }
/// ```
///
/// **For a number** (a tuple struct with one unsigned integer), add `#[arg(prefix = "u")]`. It generates `FromStr`
/// (reads both `u3` and `3`, but no leading zeros), `Display` and `Debug` (`u3`). There is no list of values, so
/// `omochabox::Arg` is not implemented. `offset = 1` shifts the written number from the internal value (internal 0
/// is `p1`), and `min = 1` / `max = CONSTANT` limit the written number (inclusive; `min` defaults to `offset`).
///
/// ```ignore
/// #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Arg)]
/// #[arg(prefix = "p", offset = 1, max = MAX_PLAYERS, what = "seat")]
/// pub struct Seat(u8); // internal 0 to 5 are written p1 to p6
/// ```
///
/// ```ignore
/// #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Arg)]
/// #[arg(prefix = "u", what = "unit")]
/// pub struct UnitId(pub u32);
/// ```
///
/// Generated code refers to `::omochabox::rule::ParseKeyError`. If you use the crate under another name, write
/// `#[arg(crate = path::to::omochabox)]`.
#[proc_macro_derive(Arg, attributes(arg))]
pub fn derive_arg(item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as syn::DeriveInput);
    match arg_derive::expand(input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
