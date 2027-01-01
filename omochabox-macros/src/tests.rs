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
                "#[rules] は mod name { ... } のインラインモジュールに付けてください",
            ),
            (
                "mod rules { fn helper() {} }",
                "#[rule(...)] を付けた関数がありません",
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
                "未知の指定です。使えるのは command / on_step",
            ),
            (
                "mod r { #[rule(status, command)] fn a(s: &S) -> Status { todo!() } }",
                "status / clock / step_when / guard はほかの指定と一緒に書けません",
            ),
            (
                "mod r { #[rule(command, always)] fn a(s: S) -> Outcome { todo!() } }",
                "always は on_step にだけ指定できます",
            ),
            (
                r#"mod r { #[rule(on_step, order = 1, name = "x")] fn a(s: S) -> Outcome { todo!() } }"#,
                "name は command にだけ指定できます",
            ),
            (
                "mod r { #[rule(on_step, order = 1, staging)] fn a(s: S) -> Outcome { todo!() } }",
                "staging は command にだけ指定できます",
            ),
            (
                "mod r { #[rule(on_step)] fn a(s: S) -> Outcome { todo!() } }",
                "on_step には実行順 order = N の指定が必要です",
            ),
            (
                "mod r { #[rule(command, order = 1)] fn a(s: S) -> Outcome { todo!() } }",
                "command に order は指定できません",
            ),
            (
                "mod r { #[rule(command, on_step, order = 1)] fn a(s: S) -> Outcome { todo!() } }",
                "#[rule(command)] / #[rule(on_step, order = N)] / #[rule(status)] / #[rule(clock)] / #[rule(step_when)] / #[rule(guard)] のどれかを指定してください",
            ),
            (
                "mod r { #[rule()] fn a(s: S) -> Outcome { todo!() } }",
                "のどれかを指定してください",
            ),
            (
                r#"mod r { #[rule(command, name = "Bad-Name")] fn a(s: S) -> Outcome { todo!() } }"#,
                "name は英小文字で始まり、英小文字・数字・_ だけの名前にしてください",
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
                "ルール関数にジェネリクスは使えません",
            ),
            (
                "mod r { #[rule(command)] async fn a(s: S) -> Outcome { todo!() } }",
                "ルール関数は async / unsafe にできません",
            ),
            (
                "mod r { #[rule(command)] unsafe fn a(s: S) -> Outcome { todo!() } }",
                "ルール関数は async / unsafe にできません",
            ),
            (
                "mod r { #[rule(command)] fn a(s: S) -> S { todo!() } }",
                "ルール関数の戻り値は `Outcome` にしてください",
            ),
            (
                "mod r { #[rule(command)] fn a(s: S) { todo!() } }",
                "ルール関数の戻り値は `Outcome` にしてください",
            ),
            (
                "mod r { #[rule(command)] fn a(s: &S) -> Outcome { todo!() } }",
                "状態は参照ではなく値で受け取ってください",
            ),
            (
                "mod r { #[rule(command)] fn a(self) -> Outcome { todo!() } }",
                "self は使えません。先頭の引数は状態(state: 型)です",
            ),
            (
                "mod r { #[rule(command)] fn a() -> Outcome { todo!() } }",
                "先頭の引数に状態(state: 型)が必要です",
            ),
            (
                "mod r { #[rule(command)] fn a(s: S, (x, y): (u32, u32)) -> Outcome { todo!() } }",
                "引数は `名前: 型` の形にしてください",
            ),
            (
                "mod r { #[rule(command)] fn a(s: S, name: &str) -> Outcome { todo!() } }",
                "コマンドの引数は参照ではなく値の型にしてください",
            ),
            (
                "mod r { #[rule(on_step, order = 1)] fn a(s: S, n: u32) -> Outcome { todo!() } }",
                "on_step ルールの引数は状態だけにしてください",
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
                "状態の型が他のルールと異なります(他のルールは `S`)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(command)] fn b(s: S) -> other::Outcome { todo!() }
                }",
                "戻り値の型が他のルールと異なります(他のルールは `Outcome`)",
            ),
            (
                r#"mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(command, name = "a")] fn b(s: S) -> Outcome { todo!() }
                }"#,
                "コマンド名 `a` が `a` と重複しています",
            ),
            (
                "mod r { #[rule(command)] fn step(s: S) -> Outcome { todo!() } }",
                "`step` は台本の組み込みの語なので、コマンド名にできません",
            ),
            (
                "mod r {
                    #[rule(on_step, order = 1)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(on_step, order = 1)] fn b(s: S) -> Outcome { todo!() }
                }",
                "order = 1 が `a` と重複しています(実行順が決まりません)",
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
            "`Traced`(診断値つきの結果)を返せるのはコマンドだけです",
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
                "#[rule(guard)] は1つだけです(`g1` と重複)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(guard)] fn g(s: &S) -> Option<E> { todo!() }
                }",
                "guard は状態とコマンドを参照で受け取ってください(state: &型, command: &Command)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(guard)] fn g(s: S, c: Command) -> Option<E> { todo!() }
                }",
                "guard は状態とコマンドを参照で受け取ってください(state: &型, command: &Command)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(guard)] fn g<T>(s: &S, c: &Command) -> Option<E> { todo!() }
                }",
                "guard の関数にジェネリクス・async・unsafe は使えません",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(guard)] fn g(s: &T, c: &Command) -> Option<E> { todo!() }
                }",
                "状態の型が他のルールと異なります(他のルールは `S`)",
            ),
            (
                "mod r { #[rule(guard, command)] fn g(s: &S, c: &Command) -> Option<E> { todo!() } }",
                "status / clock / step_when / guard はほかの指定と一緒に書けません",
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
                "#[rule(status)] は1つだけです(`s1` と重複)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(clock)] fn c<T>(s: &S) -> Option<u64> { todo!() }
                }",
                "status / clock / step_when の関数にジェネリクス・async・unsafe は使えません",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(step_when)] fn w(s: S) -> bool { todo!() }
                }",
                "status / clock / step_when は状態を参照で受け取ってください(state: &型)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(step_when)] fn w(s: &mut S) -> bool { todo!() }
                }",
                "status / clock / step_when は状態を参照で受け取ってください(state: &型)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(status)] fn st(s: &S, n: u32) -> Status { todo!() }
                }",
                "status / clock / step_when の引数は状態の参照1つだけにしてください(state: &型)",
            ),
            (
                "mod r {
                    #[rule(command)] fn a(s: S) -> Outcome { todo!() }
                    #[rule(status)] fn st(s: &T) -> Status { todo!() }
                }",
                "状態の型が他のルールと異なります(他のルールは `S`)",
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
                "#[derive(Arg)] は列挙(enum)か、整数を1つ持つタプル構造体にだけ使えます",
            ),
            (
                "enum E<T> { A(T) }",
                "#[derive(Arg)] の列挙にジェネリクスは使えません",
            ),
            ("enum E {}", "#[derive(Arg)] の列挙には列挙子が1つ以上要ります"),
            (
                r#"#[arg(prefix = "u")] enum E { A }"#,
                "prefix は番号(整数を1つ持つタプル構造体)に使う指定です",
            ),
            (
                r#"#[arg(wat = "x")] enum E { A }"#,
                "未知の指定です。列挙に使えるのは what",
            ),
            (
                r#"enum E { #[arg(name = "x")] Seat(Seat) }"#,
                "値を包む列挙子には name / alias を付けられません",
            ),
            (
                "enum E { A { x: u32 } }",
                "#[derive(Arg)] の列挙子は、単位の列挙子か、値を1つ包む列挙子(`Seat(Seat)`)だけです",
            ),
            (
                "enum E { Pair(u32, u32) }",
                "#[derive(Arg)] の列挙子は、単位の列挙子か、値を1つ包む列挙子(`Seat(Seat)`)だけです",
            ),
            (
                r#"enum E { #[arg(nam = "x")] A }"#,
                "未知の指定です。列挙子に使えるのは name",
            ),
            (
                r#"enum E { A, #[arg(name = "a")] B }"#,
                "名前 `a` が `A` と重複しています",
            ),
            (
                r#"enum E { A, #[arg(alias = "a")] B }"#,
                "別名 `a` が `A` の名前と重複しています",
            ),
            (
                r#"enum E { #[arg(name = "a b")] A }"#,
                "name は空でなく、空白・\"・\\・# を含まない名前にしてください",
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
                "#[derive(Arg)] の番号にジェネリクスは使えません",
            ),
            (
                r#"#[arg(prefix = "u")] struct U { id: u32 }"#,
                "#[derive(Arg)] の構造体は、整数を1つ持つタプル構造体(`struct UnitId(u32);`)にしてください",
            ),
            (
                r#"#[arg(prefix = "u")] struct U(u32, u32);"#,
                "#[derive(Arg)] の番号は値を1つだけ持ちます",
            ),
            (
                r#"#[arg(prefix = "u1")] struct U(u32);"#,
                "prefix は英字だけの空でない文字列にしてください",
            ),
            (
                r#"#[arg(prefix = "u", start = 1)] struct U(u32);"#,
                "未知の指定です。番号に使えるのは prefix",
            ),
            (
                "struct U(u32);",
                "#[derive(Arg)] の番号には #[arg(prefix = \"…\")] が要ります",
            ),
            (
                r#"#[arg(prefix = "p", offset = 1, min = 0)] struct U(u8);"#,
                "min は offset 以上にしてください",
            ),
        ],
        arg_error,
    );
}
