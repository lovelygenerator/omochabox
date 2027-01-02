//! JavaScript との受け渡し。`playground/log` と `playground/rules` の両方の wasm が、このファイルをそのまま使う。
//!
//! 文字列だけを受け渡すので、`wasm-bindgen` は使わない。手順は次のとおり:
//!   1. `input(長さ)` が返す場所に、UTF-8 の文字列を書く(項目の区切りは `\0`)
//!   2. それぞれの wasm の関数(`run()` など)を呼ぶ。返り値は成功なら 1、失敗なら 0
//!   3. `output()` から `output_len()` バイトを読む(失敗のときは理由)
//!
//! panic すると wasm は止まるが、メモリは読める。理由は `take_panic()` の後に 3 と同じ手順で読む。

use std::cell::{Cell, RefCell};
use std::sync::Once;

use omochabox::Lang;
use omochabox_runtime::{scenario, Format};

thread_local!(static ENGLISH: Cell<bool> = const { Cell::new(false) });

/// ページに出す文と、ログの枠・台本の誤りを英語にするか(0 なら日本語)。見本の文言は変わらない。
#[no_mangle]
pub extern "C" fn set_english(on: u32) {
    ENGLISH.set(on != 0);
    if on != 0 { Lang::En } else { Lang::Ja }.set();
}

/// 英語で出すか。
pub fn english() -> bool {
    ENGLISH.get()
}

/// ページの言葉に合わせて、日本語か英語の文を作る(書式は `format!` と同じ)。
macro_rules! tr {
    ($ja:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::io::english() {
            format!($en $(, $arg)*)
        } else {
            format!($ja $(, $arg)*)
        }
    };
}
pub(crate) use tr;

/// 名前からログの形式を選ぶ。空なら台本の先頭の指定に従う。
pub fn format(name: &str, source: &str) -> Result<Format, String> {
    let header = scenario::header(source).map_err(|e| e.to_string())?;
    match name {
        "" => Ok(header.format.map_or(Format::Text, |(_, f)| f)),
        "text" => Ok(Format::Text),
        "brief" => Ok(Format::Brief),
        "jsonl" => Ok(Format::JsonLines),
        other => Err(tr!(
            "形式「{other}」はありません",
            "there is no format `{other}`"
        )),
    }
}

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static PANIC: RefCell<String> = const { RefCell::new(String::new()) };
}

/// 入力の場所を `len` バイト分用意し、その先頭を返す。
#[no_mangle]
pub extern "C" fn input(len: usize) -> *mut u8 {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            PANIC.with(|p| *p.borrow_mut() = info.to_string());
        }));
    });
    INPUT.with(|i| {
        let mut input = i.borrow_mut();
        *input = vec![0; len];
        input.as_mut_ptr()
    })
}

/// 最後の panic の理由を、出力に移す。
#[no_mangle]
pub extern "C" fn take_panic() {
    set_output(PANIC.with(|p| p.take()));
}

/// 出力の先頭。
#[no_mangle]
pub extern "C" fn output() -> *const u8 {
    OUTPUT.with(|o| o.borrow().as_ptr())
}

/// 出力のバイト数。
#[no_mangle]
pub extern "C" fn output_len() -> usize {
    OUTPUT.with(|o| o.borrow().len())
}

/// 入力を `f` に渡し、結果を出力に置く。成功なら 1。
pub fn answer(f: impl FnOnce(&str) -> Result<String, String>) -> u32 {
    let input = INPUT.with(|i| i.take());
    let result = match std::str::from_utf8(&input) {
        Ok(input) => f(input),
        Err(e) => Err(tr!(
            "入力が UTF-8 ではありません: {e}",
            "the input is not UTF-8: {e}"
        )),
    };
    let ok = result.is_ok();
    set_output(result.unwrap_or_else(|e| e));
    u32::from(ok)
}

fn set_output(text: String) {
    OUTPUT.with(|o| *o.borrow_mut() = text.into_bytes());
}
