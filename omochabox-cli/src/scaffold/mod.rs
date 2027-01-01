//! 足場の生成: カタログの足場(`Kind::Pattern`)を、名前と引数を当てたルール・テスト・台本のファイルにする。
//!
//! 生成は一度だけ。生成したファイルは利用者のコードになり、作り直さない(既にあるファイルは上書きしない)。
//! テンプレートは `{{名前}}` を置き換えるだけの手書きの置換(依存なし)。

use std::fmt;

use crate::catalog::{find, Kind, Mechanic};

mod names;
mod state_machine;

pub use names::{camel, is_name};

/// 生成する1ファイル。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct File {
    /// ルールのクレートからの相対パス(`src/door.rs` など)
    pub path: String,
    /// 中身
    pub body: String,
}

/// 生成できなかった理由。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
    /// カタログにない識別子
    Unknown(String),
    /// 足場ではない(部品・機能)
    NotPattern(String),
    /// 名前が snake_case の識別子でない・使えない語
    BadName(String),
    /// 知らない引数
    UnknownParam(String),
    /// 引数の値が読めない
    BadParam {
        /// 引数の名前
        name: String,
        /// 理由
        reason: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unknown(id) => write!(f, "カタログに「{id}」はありません(pattern list で一覧)"),
            Error::NotPattern(id) => write!(f, "「{id}」は足場ではないので生成できません(pattern show で使い方)"),
            Error::BadName(n) => write!(f, "名前「{n}」は使えません(snake_case の識別子で、Rust の予約語と台本の組み込みの語を除く)"),
            Error::UnknownParam(n) => write!(f, "引数「{n}」はありません(pattern show で引数の一覧)"),
            Error::BadParam { name, reason } => write!(f, "引数 {name}: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

const TEMPLATES: &[(&str, [&str; 3])] = &[
    (
        "state-machine",
        [
            include_str!("../../templates/state-machine/rules.rs"),
            include_str!("../../templates/state-machine/test.rs"),
            include_str!("../../templates/state-machine/scenario.scn"),
        ],
    ),
    (
        "cooldown",
        [
            include_str!("../../templates/cooldown/rules.rs"),
            include_str!("../../templates/cooldown/test.rs"),
            include_str!("../../templates/cooldown/scenario.scn"),
        ],
    ),
    (
        "resource",
        [
            include_str!("../../templates/resource/rules.rs"),
            include_str!("../../templates/resource/test.rs"),
            include_str!("../../templates/resource/scenario.scn"),
        ],
    ),
];

/// `{{key}}` を置き換える。置き換えなかった `{{…}}` が残っていたら panic する(テンプレートの誤り)。
pub(crate) fn render(template: &str, values: &[(&str, String)]) -> String {
    let mut out = template.to_string();
    for (k, v) in values {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
    }
    assert!(
        !out.contains("{{"),
        "テンプレートに置き換えていない語が残っている:\n{out}"
    );
    out
}

/// 足場を生成する。`name` はモジュールの名前(snake_case)、`krate` はルールのクレートの名前
/// (`-` は `_` にする)、`params` は `(名前, 値)`(ないものは既定の値)。
///
/// # Errors
///
/// カタログにない・足場でない・名前が使えない・引数が読めないとき。
pub fn generate(
    id: &str,
    name: &str,
    krate: &str,
    params: &[(String, String)],
) -> Result<Vec<File>, Error> {
    let m = find(id).ok_or_else(|| Error::Unknown(id.to_string()))?;
    if m.kind != Kind::Pattern {
        return Err(Error::NotPattern(id.to_string()));
    }
    if !is_name(name) {
        return Err(Error::BadName(name.to_string()));
    }
    for (k, _) in params {
        if !m.params.iter().any(|p| p.name == k) {
            return Err(Error::UnknownParam(k.clone()));
        }
    }
    let get = |key: &str| -> String {
        params
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .or_else(|| {
                m.params
                    .iter()
                    .find(|p| p.name == key)
                    .map(|p| p.default.to_string())
            })
            .unwrap_or_default()
    };
    let mut values: Vec<(&str, String)> = vec![
        ("name", name.to_string()),
        ("crate", krate.replace('-', "_")),
    ];
    match id {
        "state-machine" => {
            values.extend(
                state_machine::Machine::parse(&get("states"), &get("transitions"))?.values(),
            );
        }
        "cooldown" => {
            let n = number(&get("cooldown"), "cooldown", 1)?;
            values.push(("cooldown", n.to_string()));
        }
        "resource" => {
            let max = number(&get("max"), "max", 2)?;
            let start = number(&get("start"), "start", 0)?;
            if start > max {
                return Err(Error::BadParam {
                    name: "start".into(),
                    reason: format!("{start} は上限 {max} を超えています"),
                });
            }
            values.push(("max", max.to_string()));
            values.push(("start", start.to_string()));
            values.push(("over", (max + 2).to_string()));
            values.push(("too_much", (max + 1).to_string()));
        }
        _ => unreachable!("足場のテンプレートがない: {id}"),
    }
    let paths = [
        format!("src/{name}.rs"),
        format!("tests/{name}.rs"),
        format!("scenarios/{name}.scn"),
    ];
    Ok(paths
        .into_iter()
        .zip(templates(id))
        .map(|(path, template)| File {
            path,
            body: render(template, &values),
        })
        .collect())
}

/// 足場のテンプレート(ルール・テスト・台本の順)。
fn templates(id: &str) -> [&'static str; 3] {
    TEMPLATES
        .iter()
        .find(|(t, _)| *t == id)
        .map(|(_, files)| *files)
        .expect("足場にはテンプレートがある")
}

fn number(s: &str, name: &str, min: u32) -> Result<u32, Error> {
    match s.trim().parse::<u32>() {
        Ok(n) if n >= min => Ok(n),
        _ => Err(Error::BadParam {
            name: name.into(),
            reason: format!("{min} 以上の整数を書いてください(「{s}」)"),
        }),
    }
}

/// 足場の説明(生成した後にすること)。
pub fn next_steps(m: &Mechanic, name: &str) -> String {
    format!(
        "生成した後に:\n  1. src/lib.rs がなければ作って `pub mod {name};` を書く(あれば足してある)\n  2. Cargo.toml の [dependencies] に omochabox、[dev-dependencies] に omochabox-runtime を足す(なければ)\n  3. cargo test --test {name}\n  ルールの説明: cargo omochabox pattern show {}\n",
        m.id
    )
}
