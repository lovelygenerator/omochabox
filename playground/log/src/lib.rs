//! ブラウザの playground で、台本を実行してログを返す。ルールも文言も見本のクレートのものをそのまま使う。
//! JavaScript との受け渡しは `io.rs`。

mod bomb;
mod io;

use io::tr;
use omochabox_runtime::cli::{find, Entry};
use omochabox_runtime::scenario;

/// 載せるゲームの登録表。
fn entries() -> Vec<Entry> {
    [
        &[Entry::new::<bomb::BombText>("bomb")],
        tutorial_frog::ENTRIES,
        tutorial_duel::ENTRIES,
        tutorial_auction::ENTRIES,
        tutorial_errand::ENTRIES,
        tutorial_paint::ENTRIES,
        game_rts_skirmish::ENTRIES,
        game_boardgame_frontier::ENTRIES,
        game_boardgame_reversi::ENTRIES,
        game_boardgame_chess::ENTRIES,
        game_boardgame_shogi::ENTRIES,
        game_boardgame_gomoku::ENTRIES,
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
    let format = io::format(format, source)?;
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
    find(entries, name).ok_or_else(|| {
        tr!(
            "ルール集合「{name}」はありません",
            "there is no rule set `{name}`"
        )
    })
}

/// 台本を実行する。入力は `ルール集合 \0 役割 \0 形式 \0 台本`。
#[no_mangle]
pub extern "C" fn run() -> u32 {
    io::answer(|input| {
        let mut parts = input.splitn(4, '\0');
        let mut next = || {
            parts
                .next()
                .ok_or_else(|| tr!("入力の項目が足りません", "the input has too few items"))
        };
        run_script(next()?, next()?, next()?, next()?)
    })
}

/// ルール集合を説明する。入力は `ルール集合`。
#[no_mangle]
pub extern "C" fn describe() -> u32 {
    io::answer(describe_entry)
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
        assert!(run_script("nothing", "", "", "").is_err());
        assert!(run_script("frog", "p1", "", "start 1\n").is_err());
    }
}
