//! `Script` のエラーの返し方と、複数のスレッドから呼んだときの結果。

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::thread;

use omochabox::Lang;
use omochabox_yomi::yomi_core::{IntoValue, Registry, Source, Value, VmErrorKind};
use omochabox_yomi::{Script, State};

const SOURCE: &str = "\
struct Bag { n: int, xs: list<int> }
const TABLE: list<int> = [3, 1, 4, 1, 5]
fn init() -> Bag { return Bag { n: 0, xs: [1, 2] } }
fn add(s: Bag, k: int) -> (Bag, list<int>) {
    let mut b = s
    b.n += TABLE[k % 5]
    b.xs[k % 2] = b.n
    return (b, [b.n])
}
fn bad_index(s: Bag) -> (Bag, list<int>) {
    return (s, [s.xs[9]])
}
fn forever(s: Bag) -> (Bag, list<int>) {
    let mut i = 0
    while i < 1 {
        i = 0
    }
    return (s, [])
}
";

struct Bag;

fn script() -> Script {
    Script::new(&[Source::core("bag", SOURCE)], Registry::new()).unwrap_or_else(|e| panic!("{e}"))
}

fn add(script: &Script, state: State<Bag>, k: i64) -> (State<Bag>, Vec<i64>) {
    let out = script.apply("bag::add", state, vec![k.into_value()]);
    (out.state, out.events)
}

/// `n` 回足した最後の状態の表記とイベント。
fn play(script: &Script, n: i64) -> (String, Vec<i64>) {
    let mut state = script.init::<Bag>("bag::init");
    let mut events = Vec::new();
    for k in 0..n {
        let (next, e) = add(script, state, k);
        state = next;
        events.extend(e);
    }
    (format!("{state:?}"), events)
}

#[test]
fn 無い_fn_を_call_すると_err_が返る() {
    let e = script().call("bag::nothing", Vec::new()).unwrap_err();
    assert_eq!(e.kind, VmErrorKind::EntryNotFound("bag::nothing".into()));
}

#[test]
fn 実行時エラーの後も続けて呼べる() {
    let script = script();
    let state = || script.init::<Bag>("bag::init");
    let call = |name: &str| script.call(name, vec![state().into_value()]).unwrap_err();
    let e = call("bag::bad_index");
    assert_eq!(e.kind, VmErrorKind::IndexOutOfRange { index: 9, len: 2 });
    assert_eq!(e.line, Some(11));
    assert_eq!(call("bag::forever").kind, VmErrorKind::CostLimitExceeded);
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        script.apply::<Bag, i64>("bag::bad_index", state(), Vec::new())
    }));
    assert!(panicked.is_err());
    assert_eq!(add(&script, state(), 0).1, [3]);
}

#[test]
fn 別のスレッドで呼んでも結果とエラーの行は同じ() {
    let script = script();
    let expected = play(&script, 200);
    // 置き場(32)より多いスレッドで同時に呼ぶ
    thread::scope(|s| {
        for _ in 0..40 {
            s.spawn(|| {
                assert_eq!(play(&script, 200), expected);
                let bag: Value = script.init::<Bag>("bag::init").into_value();
                let e = script.call("bag::bad_index", vec![bag]).unwrap_err();
                assert_eq!(e.line, Some(11));
            });
        }
    });
}

#[test]
fn 状態をスレッドの間で渡しても続きから進められる() {
    let script = script();
    let mut moved = script.init::<Bag>("bag::init");
    let mut stayed = moved.clone();
    for k in 0..20 {
        moved = thread::scope(|s| s.spawn(|| add(&script, moved, k).0).join().unwrap());
        stayed = add(&script, stayed, k).0;
        assert_eq!(moved, stayed);
        assert_eq!(format!("{moved:?}"), format!("{stayed:?}"));
    }
}

#[test]
fn 状態の型が違う戻り値は_返した_fn_の所で見つかる() {
    let source = "\
struct Bag { n: int }
struct Box { n: int }
fn init() -> Bag { return Bag { n: 0 } }
fn swap(s: Bag) -> (Box, list<int>) { return (Box { n: s.n }, []) }
";
    let script = Script::new(&[Source::core("bag", source)], Registry::new()).unwrap();
    let state = script.init::<Bag>("bag::init");
    let failed = catch_unwind(AssertUnwindSafe(|| {
        script.apply::<Bag, i64>("bag::swap", state, Vec::new())
    }));
    let reason = *failed.unwrap_err().downcast::<String>().unwrap();
    assert!(
        reason.contains("`bag::swap` が返した状態の型が違います") && reason.contains("Bag"),
        "{reason}"
    );
}

#[test]
fn コンパイルの警告と誤りは_行と文が読める() {
    let load = |body: &str| {
        let source = format!("fn f() -> int {{\n{body}\n}}\n");
        Script::compile(
            &[Source::core("m", &source)],
            Registry::new(),
            &Default::default(),
        )
    };
    let script = load("let spare = 1\n    return 2").unwrap();
    let [warning] = script.warnings() else {
        panic!("{:?}", script.warnings())
    };
    assert_eq!(warning.line, 2);
    let e = Lang::En.scope(|| load("return nothing").unwrap_err().to_string());
    assert!(
        e.starts_with("m:2:8: error: ") && e.contains("nothing"),
        "{e}"
    );
}
