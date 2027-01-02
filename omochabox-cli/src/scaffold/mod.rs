//! Generating scaffolds: turns a scaffold of the catalog (`Kind::Pattern`) into files of rules, tests and a script, with a
//! name and parameters applied.
//!
//! Generation happens once. The files become your code and are never regenerated (an existing file is not overwritten).
//! Templates only replace `{{name}}`, with a handwritten substitution (no dependencies).

use crate::lang::tr;
use std::fmt;

use crate::catalog::{find, Kind, Mechanic};

mod names;
mod state_machine;

pub use names::{camel, is_name};

/// One file to generate.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct File {
    /// The path relative to the crate of the rules (such as `src/door.rs`)
    pub path: String,
    /// The contents
    pub body: String,
}

/// Why generation failed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
    /// An identifier that is not in the catalog
    Unknown(String),
    /// Not a scaffold (a part or a feature)
    NotPattern(String),
    /// The name is not a snake_case identifier, or is a word that cannot be used
    BadName(String),
    /// An unknown parameter
    UnknownParam(String),
    /// The value of a parameter cannot be read
    BadParam {
        /// The name of the parameter
        name: String,
        /// The reason
        reason: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unknown(id) => write!(f, "{}", tr!("there is no `{id}` in the catalog (see: pattern list)", "カタログに「{id}」はありません(pattern list で一覧)")),
            Error::NotPattern(id) => write!(f, "{}", tr!("`{id}` is not a scaffold and cannot be generated (see: pattern show)", "「{id}」は足場ではないので生成できません(pattern show で使い方)")),
            Error::BadName(n) => write!(f, "{}", tr!("the name `{n}` cannot be used (it must be a snake_case identifier, not a keyword of Rust or a built-in word of scripts)", "名前「{n}」は使えません(snake_case の識別子で、Rust の予約語と台本の組み込みの語を除く)")),
            Error::UnknownParam(n) => write!(f, "{}", tr!("there is no parameter `{n}` (see: pattern show)", "引数「{n}」はありません(pattern show で引数の一覧)")),
            Error::BadParam { name, reason } => write!(f, "{}", tr!("parameter {name}: {reason}", "引数 {name}: {reason}")),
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

/// Replaces each `{{key}}`. Panics if a `{{…}}` is left over (a mistake in the template).
pub(crate) fn render(template: &str, values: &[(&str, String)]) -> String {
    let mut out = template.to_string();
    for (k, v) in values {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
    }
    assert!(
        !out.contains("{{"),
        "{}",
        tr!(
            "the template has words that were not replaced:\n{out}",
            "テンプレートに置き換えていない語が残っている:\n{out}"
        )
    );
    out
}

/// Generates a scaffold. `name` is the name of the module (snake_case), `krate` the name of the rules crate (`-` becomes
/// `_`), and `params` a list of `(name, value)` (missing ones take the default).
///
/// # Errors
///
/// If it is not in the catalog, is not a scaffold, the name cannot be used, or a parameter cannot be read.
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
                    reason: tr!(
                        "{start} is above the limit {max}",
                        "{start} は上限 {max} を超えています"
                    ),
                });
            }
            values.push(("max", max.to_string()));
            values.push(("start", start.to_string()));
            values.push(("over", (max + 2).to_string()));
            values.push(("too_much", (max + 1).to_string()));
        }
        _ => unreachable!("no template for the scaffold: {id}"),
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

/// The templates of a scaffold (rules, tests and script, in this order).
fn templates(id: &str) -> [&'static str; 3] {
    TEMPLATES
        .iter()
        .find(|(t, _)| *t == id)
        .map(|(_, files)| *files)
        .expect("every scaffold has templates")
}

fn number(s: &str, name: &str, min: u32) -> Result<u32, Error> {
    match s.trim().parse::<u32>() {
        Ok(n) if n >= min => Ok(n),
        _ => Err(Error::BadParam {
            name: name.into(),
            reason: tr!(
                "write an integer of at least {min} (got `{s}`)",
                "{min} 以上の整数を書いてください(「{s}」)"
            ),
        }),
    }
}

/// What to do after generating a scaffold.
pub fn next_steps(m: &Mechanic, name: &str) -> String {
    tr!(
        "next:\n  1. if there is no src/lib.rs, create it with `pub mod {name};` (otherwise it was already added)\n  2. add omochabox to [dependencies] and omochabox-runtime to [dev-dependencies] in Cargo.toml, if missing\n  3. cargo test --test {name}\n  the rules in words: cargo omochabox pattern show {}\n", "生成した後に:\n  1. src/lib.rs がなければ作って `pub mod {name};` を書く(あれば足してある)\n  2. Cargo.toml の [dependencies] に omochabox、[dev-dependencies] に omochabox-runtime を足す(なければ)\n  3. cargo test --test {name}\n  ルールの説明: cargo omochabox pattern show {}\n",
        m.id
    )
}
