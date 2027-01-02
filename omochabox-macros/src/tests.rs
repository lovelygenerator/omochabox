//! 規約に反する書き方が、決まった文言のコンパイルエラーになることを確かめる。
//!
//! エラーの文言は AI と利用者が書き間違いを直す手がかりなので、文言ごとに1件ずつ固定する。
//! 展開の関数を直接呼ぶので、依存(trybuild など)を足さずに文言まで確かめられる。

use crate::{arg_derive, rules_macro};

/// `#[rules]` を付けたモジュールのソースを展開し、エラーの文言を返す(展開できたら失敗)。
fn rules_error(source: &str) -> String {
    let module: syn::ItemMod = syn::parse_str(source).expect("テストのソースが読めない");
    let krate: syn::Path = syn::parse_quote!(::omochabox);
    match rules_macro::expand(module, &krate) {
        Ok(_) => panic!("エラーにならなかった:\n{source}"),
        Err(error) => error.to_string(),
    }
}

/// `#[derive(Arg)]` を付けた型のソースを展開し、エラーの文言を返す(展開できたら失敗)。
fn arg_error(source: &str) -> String {
    let input: syn::DeriveInput = syn::parse_str(source).expect("テストのソースが読めない");
    match arg_derive::expand(input) {
        Ok(_) => panic!("エラーにならなかった:\n{source}"),
        Err(error) => error.to_string(),
    }
}

/// `(ソース, 文言に含まれるべき部分)` の表を順に確かめる。
fn assert_errors(cases: &[(&str, &str)], error_of: fn(&str) -> String) {
    for (source, expected) in cases {
        let message = error_of(source);
        assert!(
            message.contains(expected),
            "文言が違う\n  ソース: {source}\n  期待: {expected}\n  実際: {message}"
        );
    }
}

#[test]
fn 規約どおりのルール宣言は展開できる() {
    let source = r#"
        mod rules {
            #[rule(command)]
            fn add(state: S, n: u32) -> Outcome { todo!() }
            #[rule(command, name = "sub", staging)]
            fn r#minus(state: S, n: u32) -> Outcome { todo!() }
            #[rule(on_step, order = 1)]
            fn tick(state: S) -> Outcome { todo!() }
            #[rule(on_step, order = 2, always)]
            fn clock_tick(state: S) -> Outcome { todo!() }
            #[rule(status)]
            fn status(state: &S) -> Status { todo!() }
            #[rule(clock)]
            fn clock(state: &S) -> Option<u64> { todo!() }
            #[rule(step_when)]
            fn running(state: &S) -> bool { todo!() }
            #[rule(guard)]
            fn guard(state: &S, command: &Command) -> Option<E> { todo!() }
        }
    "#;
    let module: syn::ItemMod = syn::parse_str(source).unwrap();
    let krate: syn::Path = syn::parse_quote!(::omochabox);
    assert!(rules_macro::expand(module, &krate).is_ok());
}

#[test]
fn rulesのモジュールの形の誤りはエラーになる() {
    assert_errors(
        &[
            (
                "mod rules;",
                "#[rules] goes on an inline module, mod name { ... }",
            ),
            (
                "mod rules { fn helper() {} }",
                "no function is marked with #[rule(...)]",
            ),
        ],
        rules_error,
    );
}

#[test]
fn ruleの指定の誤りはエラーになる() {
    assert_errors(
        &[
            (
                "mod r { #[rule(commnd)] fn a(s: S) -> Outcome { todo!() } }",
                "unknown option; expected command / on_step",
            ),
            (
                "mod r { #[rule(status, command)] fn a(s: &S) -> Status { todo!() } }",
                "status / clock / step_when / guard cannot be combined with other options (#[rule(status)] / #[rule(clock)] / #[rule(step_when)] / #[rule(guard)])",
            ),
            (
                "mod r { #[rule(command, always)] fn a(s: S) -> Outcome { todo!() } }",
                "always only applies to on_step (#[rule(on_step, order = N, always)])",
            ),
            (
                r#"mod r { #[rule(on_step, order = 1, name = "x")] fn a(s: S) -> Outcome { todo!() } }"#,
                "name only applies to command",
            ),
            (
                "mod r { #[rule(on_step, order = 1, staging)] fn a(s: S) -> Outcome { todo!() } }",
                "staging only applies to command",
            ),
            (
                "mod r { #[rule(on_step)] fn a(s: S) -> Outcome { todo!() } }",
                "on_step needs its position: order = N",
            ),
            (
                "mod r { #[rule(command, order = 1)] fn a(s: S) -> Outcome { todo!() } }",
                "order does not apply to command",
            ),
            (
                "mod r { #[rule(command, on_step, order = 1)] fn a(s: S) -> Outcome { todo!() } }",
                "expected one of #[rule(command)] / #[rule(on_step, order = N)] / #[rule(status)] / #[rule(clock)] / #[rule(step_when)] / #[rule(guard)]",
            ),
            (
                "mod r { #[rule()] fn a(s: S) -> Outcome { todo!() } }",
                "expected one of",
            ),
            (
                r#"mod r { #[rule(command, name = "Bad-Name")] fn a(s: S) -> Outcome { todo!() } }"#,
                "name must start with a lowercase letter and contain only lowercase letters, digits and _",
            ),
        ],
        rules_error,
    );
}

#[test]
fn ルール関数のシグネチャの誤りはエラーになる() {
    assert_errors(
        &[
            (
                "mod r { #[rule(command)] fn a<T>(s: S) -> Outcome { todo!() } }",
                "a rule function cannot have generics",
            ),
            (
                "mod r { #[rule(command)] async fn a(s: S) -> Outcome { todo!() } }",
                "a rule function cannot be async or unsafe",
            ),
            (
                "mod r { #[rule(command)] unsafe fn a(s: S) -> Outcome { todo!() } }",
                "a rule function cannot be async or unsafe",
            ),
            (
                "mod r { #[rule(command)] fn a(s: S) -> S { todo!() } }",
                "a rule function must return `Outcome` (or `Traced`, for a command with a diagnostic value)",
            ),
            (
                "mod r { #[rule(command)] fn a(s: S) { todo!() } }",
                "a rule function must return `Outcome` (or `Traced`, for a command with a diagnostic value)",
            ),
            (
                "mod r { #[rule(command)] fn a(s: &S) -> Outcome { todo!() } }",
                "take the state by value, not by reference (rules are pure functions)",
            ),
            (
                "mod r { #[rule(command)] fn a(self) -> Outcome { todo!() } }",
                "self is not allowed; the first argument is the state (state: Type)",
            ),
            (
                "mod r { #[rule(command)] fn a() -> Outcome { todo!() } }",
                "the first argument must be the state (state: Type)",
            ),
            (
                "mod r { #[rule(command)] fn a(s: S, (x, y): (u32, u32)) -> Outcome { todo!() } }",
                "write each argument as `name: Type`",
            ),
            (
                "mod r { #[rule(command)] fn a(s: S, name: &str) -> Outcome { todo!() } }",
                "command arguments must be value types, not references",
            ),
            (
                "mod r { #[rule(on_step, order = 1)] fn a(s: S, n: u32) -> Outcome { todo!() } }",
                "an on_step rule takes only the state (make it a command to take more arguments)",
            ),
        ],
        rules_error,
    );
}

#[test]
fn ルールどうしの食い違いはエラーになる() {
    assert_errors(
        &[
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(command)] fn b(s: T) -> Outcome { todo!() }
                }",
                "the state type differs from the other rules (they use `S`)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(command)] fn b(s: S) -> other::Outcome { todo!() }
                }",
                "the return type differs from the other rules (they return `Outcome`)",
            ),
            (
                r#"mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(command, name = "a")] fn b(s: S) -> Outcome { todo!() }
                }"#,
                "the command name `a` is already used by `a`",
            ),
            (
                "mod r { #[rule(command)] fn step(s: S) -> Outcome { todo!() } }",
                "`step` is a built-in script word and cannot be a command name (keep the function name and change the name used in scripts with #[rule(command, name = \"…\")])",
            ),
            (
                "mod r {
                    #[rule(on_step, order = 1)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(on_step, order = 1)] fn b(s: S) -> Outcome { todo!() }
                }",
                "order = 1 is already used by `a` (the execution order would be ambiguous)",
            ),
        ],
        rules_error,
    );
}

#[test]
fn tracedを返せるのはコマンドだけ() {
    assert_errors(
        &[(
            "mod r { #[rule(on_step, order = 1)] fn a(s: S) -> Traced { todo!() } }",
            "only commands can return `Traced` (a result with a diagnostic value); return `Outcome` from on_step",
        )],
        rules_error,
    );
}

#[test]
fn guardの誤りはエラーになる() {
    assert_errors(
        &[
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(guard)] fn g1(s: &S, c: &Command) -> Option<E> { todo!() }
                    #[rule(guard)] fn g2(s: &S, c: &Command) -> Option<E> { todo!() }
                }",
                "only one #[rule(guard)] is allowed (already on `g1`)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(guard)] fn g(s: &S) -> Option<E> { todo!() }
                }",
                "guard takes the state and the command by reference (state: &Type, command: &Command)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(guard)] fn g(s: S, c: Command) -> Option<E> { todo!() }
                }",
                "guard takes the state and the command by reference (state: &Type, command: &Command)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(guard)] fn g<T>(s: &S, c: &Command) -> Option<E> { todo!() }
                }",
                "a guard function cannot have generics or be async or unsafe",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(guard)] fn g(s: &T, c: &Command) -> Option<E> { todo!() }
                }",
                "the state type differs from the other rules (they use `S`)",
            ),
            (
                "mod r { #[rule(guard, command)] fn g(s: &S, c: &Command) -> Option<E> { todo!() } }",
                "status / clock / step_when / guard cannot be combined with other options (#[rule(status)] / #[rule(clock)] / #[rule(step_when)] / #[rule(guard)])",
            ),
        ],
        rules_error,
    );
}

#[test]
fn statusとclockとstep_whenの誤りはエラーになる() {
    assert_errors(
        &[
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(status)] fn s1(s: &S) -> Status { todo!() }
                    #[rule(status)] fn s2(s: &S) -> Status { todo!() }
                }",
                "only one #[rule(status)] is allowed (already on `s1`)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(clock)] fn c<T>(s: &S) -> Option<u64> { todo!() }
                }",
                "a status / clock / step_when function cannot have generics or be async or unsafe",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(step_when)] fn w(s: S) -> bool { todo!() }
                }",
                "status / clock / step_when take the state by reference (state: &Type)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(step_when)] fn w(s: &mut S) -> bool { todo!() }
                }",
                "status / clock / step_when take the state by reference (state: &Type)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(status)] fn st(s: &S, n: u32) -> Status { todo!() }
                }",
                "status / clock / step_when take exactly one argument, a reference to the state (state: &Type)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(status)] fn st(s: &T) -> Status { todo!() }
                }",
                "the state type differs from the other rules (they use `S`)",
            ),
        ],
        rules_error,
    );
}

#[test]
fn 規約どおりのargは展開できる() {
    let sources = [
        r#"#[arg(what = "難易度")] enum D { Casual, #[arg(name = "hard", alias = "h")] Veteran }"#,
        "enum Role { Spectator, Seat(Seat) }",
        r#"#[arg(prefix = "p", offset = 1, max = 6, what = "席")] struct Seat(u8);"#,
    ];
    for source in sources {
        let input: syn::DeriveInput = syn::parse_str(source).unwrap();
        assert!(arg_derive::expand(input).is_ok(), "展開できない: {source}");
    }
}

#[test]
fn 列挙のargの誤りはエラーになる() {
    assert_errors(
        &[
            (
                "union U { a: u32 }",
                "#[derive(Arg)] only works on an enum or a tuple struct with one integer",
            ),
            (
                "enum E<T> { A(T) }",
                "an enum with #[derive(Arg)] cannot have generics",
            ),
            ("enum E {}", "an enum with #[derive(Arg)] needs at least one variant"),
            (
                r#"#[arg(prefix = "u")] enum E { A }"#,
                "prefix is for numbers (a tuple struct with one integer)",
            ),
            (
                r#"#[arg(wat = "x")] enum E { A }"#,
                "unknown option; an enum accepts what",
            ),
            (
                r#"enum E { #[arg(name = "x")] Seat(Seat) }"#,
                "a variant that wraps a value cannot have name / alias (it is read and written as its inner type)",
            ),
            (
                "enum E { A { x: u32 } }",
                "variants for #[derive(Arg)] must be unit variants or wrap exactly one value (`Seat(Seat)`)",
            ),
            (
                "enum E { Pair(u32, u32) }",
                "variants for #[derive(Arg)] must be unit variants or wrap exactly one value (`Seat(Seat)`)",
            ),
            (
                r#"enum E { #[arg(nam = "x")] A }"#,
                "unknown option; a variant accepts name",
            ),
            (
                r#"enum E { A, #[arg(name = "a")] B }"#,
                "the name `a` is already used by `A`",
            ),
            (
                r#"enum E { A, #[arg(alias = "a")] B }"#,
                "the alias `a` is already used by `A`",
            ),
            (
                r#"enum E { #[arg(name = "a b")] A }"#,
                "name must be non-empty and contain no whitespace, \", \\ or #",
            ),
        ],
        arg_error,
    );
}

#[test]
fn 番号のargの誤りはエラーになる() {
    assert_errors(
        &[
            (
                r#"#[arg(prefix = "u")] struct U<T>(T);"#,
                "a number with #[derive(Arg)] cannot have generics",
            ),
            (
                r#"#[arg(prefix = "u")] struct U { id: u32 }"#,
                "a struct with #[derive(Arg)] must be a tuple struct with one integer (`struct UnitId(u32);`)",
            ),
            (
                r#"#[arg(prefix = "u")] struct U(u32, u32);"#,
                "a number with #[derive(Arg)] must hold exactly one value",
            ),
            (
                r#"#[arg(prefix = "u1")] struct U(u32);"#,
                "prefix must be a non-empty string of ASCII letters (so that it can be told from the digits)",
            ),
            (
                r#"#[arg(prefix = "u", start = 1)] struct U(u32);"#,
                "unknown option; a number accepts prefix",
            ),
            (
                "struct U(u32);",
                "a number with #[derive(Arg)] needs #[arg(prefix = \"…\")] (for example, prefix = \"u\" for u3)",
            ),
            (
                r#"#[arg(prefix = "p", offset = 1, min = 0)] struct U(u8);"#,
                "min must be at least offset (the written number is the internal value + offset)",
            ),
        ],
        arg_error,
    );
}
