//! ブラウザの playground で、台本を実行してログを返す。ルールも文言も見本のクレートのものをそのまま使う。
//!
//! JavaScript とは文字列だけを受け渡すので、`wasm-bindgen` は使わない。手順は次のとおり:
//!   1. `input(長さ)` が返す場所に、UTF-8 の文字列を書く(項目の区切りは `\0`)
//!   2. `run()`(台本の実行)か `describe()`(ルール集合の説明)を呼ぶ。返り値は成功なら 1、失敗なら 0
//!   3. `output()` から `output_len()` バイトを読む(失敗のときは理由)
//!
//! panic すると wasm は止まるが、メモリは読める。理由は `take_panic()` の後に 3 と同じ手順で読む。

use std::cell::RefCell;
use std::sync::Once;

use omochabox_runtime::cli::{find, Entry};
use omochabox_runtime::{scenario, Format};

/// 公開する見本のゲームの登録表。
fn entries() -> Vec<Entry> {
    [
        tutorial_frog::ENTRIES,
        tutorial_duel::ENTRIES,
        tutorial_auction::ENTRIES,
        tutorial_errand::ENTRIES,
        tutorial_paint::ENTRIES,
        game_rts_skirmish::ENTRIES,
        game_boardgame_frontier::ENTRIES,
        game_roguelike_delve::ENTRIES,
    ]
    .concat()
}

/// ルール集合の説明(コマンドと引数の型・役割・開始局面)の JSON。
pub fn describe_entry(name: &str) -> Result<String, String> {
    let entries = entries();
    Ok(entry(&entries, name)?.describe_json())
}

/// 台本を実行してログにする。`role` と `format` は、空なら台本の先頭の指定に従う。`role` が `referee` なら審判から見る。
pub fn run_script(name: &str, role: &str, format: &str, source: &str) -> Result<String, String> {
    let entries = entries();
    let entry = entry(&entries, name)?;
    let header = scenario::header(source).map_err(|e| e.to_string())?;
    let format = match format {
        "" => header.format.map_or(Format::Text, |(_, f)| f),
        "text" => Format::Text,
        "brief" => Format::Brief,
        "jsonl" => Format::JsonLines,
        other => return Err(format!("形式「{other}」はありません")),
    };
    let role = match role {
        "" => header.role.map(|(_, role)| role),
        "referee" => None,
        role => Some(role.to_string()),
    };
    match role {
        Some(role) => entry.render_as(source, format, &role)?,
        None => entry.render(source, format),
    }
    .map_err(|e| e.to_string())
}

fn entry<'a>(entries: &'a [Entry], name: &str) -> Result<&'a Entry, String> {
    find(entries, name).ok_or_else(|| format!("ルール集合「{name}」はありません"))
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

/// 台本を実行する。入力は `ルール集合 \0 役割 \0 形式 \0 台本`。
#[no_mangle]
pub extern "C" fn run() -> u32 {
    answer(|input| {
        let mut parts = input.splitn(4, '\0');
        let mut next = || parts.next().ok_or("入力の項目が足りません");
        run_script(next()?, next()?, next()?, next()?)
    })
}

/// ルール集合を説明する。入力は `ルール集合`。
#[no_mangle]
pub extern "C" fn describe() -> u32 {
    answer(describe_entry)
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

fn answer(f: impl FnOnce(&str) -> Result<String, String>) -> u32 {
    let input = INPUT.with(|i| i.take());
    let result = match std::str::from_utf8(&input) {
        Ok(input) => f(input),
        Err(e) => Err(format!("入力が UTF-8 ではありません: {e}")),
    };
    let ok = result.is_ok();
    set_output(result.unwrap_or_else(|e| e));
    u32::from(ok)
}

fn set_output(text: String) {
    OUTPUT.with(|o| *o.borrow_mut() = text.into_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 役割と形式は_指定がなければ台本の先頭に従う() {
        let source = "#!as p1\n#!format jsonl\nstart 1\n";
        let header = run_script("duel", "", "", source).unwrap();
        assert!(header.starts_with('{'), "{header}");
        assert_eq!(header, run_script("duel", "p1", "jsonl", source).unwrap());
        let referee = run_script("duel", "referee", "text", source).unwrap();
        assert!(referee.starts_with('['), "{referee}");
    }

    #[test]
    fn 台本の誤りは行番号つきで返す() {
        let e = run_script("frog", "", "", "start 1\njump\n").unwrap_err();
        assert!(e.contains('2'), "{e}");
        assert!(run_script("chess", "", "", "").is_err());
        assert!(run_script("frog", "p1", "", "start 1\n").is_err());
    }
}
