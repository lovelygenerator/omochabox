//! ブラウザの playground で、ページの欄に書かれた yomi のルールで台本を実行し、ログを返す。
//!
//! コマンドの読み取り・文言・画面は見本のクレートのものをそのまま使い、ルールの中身だけを yomi の `fn` に
//! 差し替える([`ScriptRuntime`])。「新しく作る」では、コマンド・イベント・文言も欄の中で宣言する
//! ([`run_new`])。JavaScript との受け渡しは `playground/log/src/io.rs`。

mod bomb_game;
#[path = "../../log/src/bomb.rs"]
mod bomb_text;
mod frog_game;
#[path = "../../log/src/io.rs"]
mod io;
mod new_game;
mod script;

pub use bomb_game::BombGame;
pub use frog_game::FrogGame;
pub use io::set_english;
pub use new_game::{run_new, NewReport};
pub use script::{compile, Game, ScriptRuntime};

use std::cell::RefCell;
use std::rc::Rc;

use io::tr;
use omochabox::RuleSet;
use omochabox_runtime::{report, scenario, Narrate};

/// 実行した結果。
#[derive(Debug, PartialEq)]
pub struct Report {
    /// ログ
    pub log: String,
    /// 誤りではないが、知らせたいこと(なければ空)
    pub note: String,
}

/// `name` のゲームの台本を、yomi のルール `rules` で実行する。`format` は、空なら台本の先頭の指定に従う。
///
/// # Errors
/// ルールをコンパイルできない・実行時エラーになった・台本が誤っているとき、その理由。
pub fn run_script(name: &str, format: &str, rules: &str, source: &str) -> Result<Report, String> {
    match name {
        "bomb" => report::<BombGame, bomb_text::BombText>(format, rules, source),
        "frog" => report::<FrogGame, tutorial_frog::narration::FrogText>(format, rules, source),
        other => Err(tr!(
            "「{other}」のルールは書き換えられません",
            "the rules of `{other}` cannot be edited"
        )),
    }
}

fn report<G: Game, N: Narrate<Rules = G::Rules>>(
    format: &str,
    rules: &str,
    source: &str,
) -> Result<Report, String>
where
    <G::Rules as RuleSet>::Event: std::fmt::Debug,
{
    let format = io::format(format, source)?;
    if scenario::header(source)
        .map_err(|e| e.to_string())?
        .role
        .is_some()
    {
        return Err(tr!(
            "このルール集合に役割はありません",
            "this rule set has no roles"
        ));
    }
    let script = Rc::new(compile::<G>(rules)?);
    let failure = Rc::new(RefCell::new(None));
    let failed = failure.clone();
    let runtime = ScriptRuntime::<G>::new(script, move |e| {
        failed.borrow_mut().get_or_insert(e);
    });
    let log = report::run::<N, _>(source, runtime, format).map_err(|e| e.to_string());
    // ルールの誤りが先(その後の台本の誤りは、ルールが止まったせいかもしれない)
    if let Some(e) = failure.take() {
        return Err(e);
    }
    Ok(Report {
        log: log?,
        note: G::note(rules).unwrap_or_default(),
    })
}

/// 台本を実行する。入力は `ルール集合 \0 形式 \0 ルール \0 台本`、出力は `知らせ \0 ログ`。
#[no_mangle]
pub extern "C" fn run_rules() -> u32 {
    io::answer(|input| {
        let mut parts = input.splitn(4, '\0');
        let mut next = || {
            parts
                .next()
                .ok_or_else(|| tr!("入力の項目が足りません", "the input has too few items"))
        };
        let r = run_script(next()?, next()?, next()?, next()?)?;
        Ok(format!("{}\0{}", r.note, r.log))
    })
}

/// 「新しく作る」のルールで台本を実行する。入力は `形式 \0 ルール \0 台本`、出力は
/// `成否(1 か 0) \0 ルール集合の説明(JSON) \0 変換後の yomi \0 今の状態 \0 ログ(失敗なら理由)`。説明・変換後の yomi・今の状態は、作れなければ空。
#[no_mangle]
pub extern "C" fn run_new_rules() -> u32 {
    io::answer(|input| {
        let mut parts = input.splitn(3, '\0');
        let mut next = || {
            parts
                .next()
                .ok_or_else(|| tr!("入力の項目が足りません", "the input has too few items"))
        };
        let r = run_new(next()?, next()?, next()?);
        let (ok, text) = match r.log {
            Ok(log) => (1, log),
            Err(e) => (0, e),
        };
        Ok(format!("{ok}\0{}\0{}\0{}\0{text}", r.info, r.core, r.state))
    })
}
