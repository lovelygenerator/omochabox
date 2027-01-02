//! 「新しく作る」: コマンド・状態・イベント・文言を、ページの欄だけで宣言するゲーム。
//!
//! 欄の中身は `omochabox-yomi` の `*.rule.yomi`(方言 `rule`)で、手元の `omochabox-yomi` コマンドで動かすものと同じ。

use std::rc::Rc;

use omochabox::Lang;
use omochabox_yomi::rule::{self, Game};

use crate::io::{self, english};
use crate::script::place;

/// 実行した結果。
#[derive(Debug)]
pub struct NewReport {
    /// ルール集合の説明(`Game::describe_json`)。コンパイルできなければ空
    pub info: String,
    /// 方言を変換した後の yomi。変換できなければ空
    pub core: String,
    /// 台本を流し終えた(または止まった)ときの状態の表示と、決着していればその結果。コンパイルできなければ空
    pub state: String,
    /// ログ。コンパイルできない・実行時エラーになった・台本が誤っているときは、その理由
    pub log: Result<String, String>,
}

/// 方言 `rule` で書いたルール `rules` で、台本 `source` を実行する。`format` は、空なら台本の先頭の指定に従う。
pub fn run_new(format: &str, rules: &str, source: &str) -> NewReport {
    let lang = if english() { Lang::En } else { Lang::Ja };
    lang.scope(|| {
        let mut report = NewReport {
            info: String::new(),
            core: rule::lower(rules).unwrap_or_default(),
            state: String::new(),
            log: Ok(String::new()),
        };
        report.log = run(format, rules, source, &mut report);
        report
    })
}

fn run(format: &str, rules: &str, source: &str, out: &mut NewReport) -> Result<String, String> {
    let game = Rc::new(Game::compile(&place(), rules)?);
    out.info = game.describe_json("new");
    let format = io::format(format, source)?;
    let run = rule::run(&game, source, Some(format));
    out.state = run.state;
    run.log.map_err(|e| e.to_string())
}
