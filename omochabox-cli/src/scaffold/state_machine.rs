//! 状態機械の足場: 引数(状態の並びと遷移の表)を読み、テンプレートに当てる値を作る。

use super::names::{camel, is_name};
use super::Error;

/// 雛形の中でコマンドの関数から呼ぶ関数(コマンドの名前にすると隠れてしまう)
const HELPERS: &[&str] = &["moved", "ignored"];

/// 1つの遷移: コマンド `command` で `from` から `to` へ移る。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Transition<'a> {
    command: &'a str,
    from: &'a str,
    to: &'a str,
}

/// 読み取った状態機械。始めの状態は `states[0]`。
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Machine<'a> {
    states: Vec<&'a str>,
    table: Vec<Transition<'a>>,
    /// コマンドの名前(表に出てきた順。重なりなし)
    commands: Vec<&'a str>,
}

fn bad(name: &str, reason: String) -> Error {
    Error::BadParam {
        name: name.into(),
        reason,
    }
}

/// カンマ区切りの欄(前後の空白を除き、空の欄は飛ばす)。
fn items(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').map(str::trim).filter(|s| !s.is_empty())
}

impl<'a> Machine<'a> {
    /// 引数 `states`(`a,b,c`)と `transitions`(`コマンド:前>後,…`)を読む。
    pub(super) fn parse(states: &'a str, transitions: &'a str) -> Result<Self, Error> {
        let states = parse_states(states)?;
        let table = parse_transitions(transitions, &states)?;
        let mut commands: Vec<&str> = Vec::new();
        for t in &table {
            if !commands.contains(&t.command) {
                commands.push(t.command);
            }
        }
        distinct("transitions", "コマンド", &commands)?;
        Ok(Machine {
            states,
            table,
            commands,
        })
    }

    /// テンプレートの `{{key}}` に当てる値。
    pub(super) fn values(&self) -> Vec<(&'static str, String)> {
        let (script, last) = self.script();
        vec![
            ("initial", self.states[0].to_string()),
            ("variants", self.variants()),
            ("table", self.table_rows()),
            ("commands", self.command_fns()),
            ("all_commands", self.all_commands()),
            ("script", script),
            ("last_Variant", camel(last)),
        ]
    }

    /// そのコマンドの遷移(表の順)。
    fn rows(&self, command: &str) -> Vec<Transition<'a>> {
        self.table
            .iter()
            .filter(|t| t.command == command)
            .copied()
            .collect()
    }

    /// `enum State` の列挙子(始めの状態に `#[default]`)。
    fn variants(&self) -> String {
        lines(self.states.iter().enumerate().map(|(i, s)| {
            let default = if i == 0 { "    #[default]\n" } else { "" };
            format!("    /// {s}\n{default}    {},", camel(s))
        }))
    }

    /// テストが照らす遷移の表 `TRANSITIONS` の行。
    fn table_rows(&self) -> String {
        lines(self.table.iter().map(|t| {
            format!(
                "    (\"{}\", State::{}, State::{}),",
                t.command,
                camel(t.from),
                camel(t.to)
            )
        }))
    }

    /// コマンドごとのルールの関数。全部の状態から移れるコマンドには「効かない」の腕を作らない。
    fn command_fns(&self) -> String {
        lines(self.commands.iter().map(|c| {
            let rows = self.rows(c);
            let doc = rows
                .iter()
                .map(|t| format!("{} → {}", t.from, t.to))
                .collect::<Vec<_>>()
                .join("、");
            let mut arms: Vec<String> = rows
                .iter()
                .map(|t| {
                    format!(
                        "            State::{} => moved(state, State::{}),",
                        camel(t.from),
                        camel(t.to)
                    )
                })
                .collect();
            if rows.len() < self.states.len() {
                arms.push(format!("            _ => ignored(state, \"{c}\"),"));
            }
            format!(
                "\n    /// {c}: {doc}\n    #[rule(command)]\n    pub fn {c}(state: State) -> Outcome {{\n        match state {{\n{}\n        }}\n    }}",
                arms.join("\n")
            )
        }))
    }

    /// `Fuzz` が選ぶコマンドの並び。
    fn all_commands(&self) -> String {
        lines(
            self.commands
                .iter()
                .map(|c| format!("        Command::{},", camel(c))),
        )
    }

    /// 台本と、台本の最後の状態。
    /// 始めの状態で効かないコマンドを1つ(あれば)、続けて表の遷移をたどれるだけたどる。
    fn script(&self) -> (String, &'a str) {
        let width = self.commands.iter().map(|c| c.len()).max().unwrap_or(0) + 2;
        let mut script = Vec::new();
        let mut current = self.states[0];
        let moves_from = |command: &str, state: &str| {
            self.table
                .iter()
                .any(|t| t.command == command && t.from == state)
        };
        if let Some(c) = self.commands.iter().find(|c| !moves_from(c, current)) {
            script.push(format!("{c:width$}# {current} では効かない"));
        }
        let mut used = vec![false; self.table.len()];
        while let Some(i) =
            (0..self.table.len()).find(|&i| !used[i] && self.table[i].from == current)
        {
            used[i] = true;
            let t = self.table[i];
            script.push(format!("{:width$}# {} → {}", t.command, t.from, t.to));
            current = t.to;
        }
        (script.join("\n"), current)
    }
}

fn lines(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join("\n")
}

fn parse_states(states: &str) -> Result<Vec<&str>, Error> {
    let states: Vec<&str> = items(states).collect();
    if states.len() < 2 {
        return Err(bad("states", "状態を2つ以上書いてください".into()));
    }
    for s in &states {
        if !is_name(s) {
            return Err(bad(
                "states",
                format!("「{s}」は snake_case の識別子にしてください"),
            ));
        }
    }
    distinct("states", "状態", &states)?;
    Ok(states)
}

/// 列挙子の名前(CamelCase)が重ならないか。同じ名前のほか、`a1` と `a_1` も重なる。
fn distinct(param: &str, what: &str, names: &[&str]) -> Result<(), Error> {
    for (i, name) in names.iter().enumerate() {
        if let Some(other) = names[..i].iter().find(|n| camel(n) == camel(name)) {
            return Err(bad(
                param,
                format!(
                    "{what}「{other}」と「{name}」の列挙子の名前が重なります(どちらも {})",
                    camel(name)
                ),
            ));
        }
    }
    Ok(())
}

fn parse_transitions<'a>(
    transitions: &'a str,
    states: &[&str],
) -> Result<Vec<Transition<'a>>, Error> {
    let bad = |reason: String| bad("transitions", reason);
    let mut table: Vec<Transition<'a>> = Vec::new();
    for item in items(transitions) {
        let shape = || bad(format!("「{item}」は コマンド:前>後 の形にしてください"));
        let (command, rest) = item.split_once(':').ok_or_else(shape)?;
        let (from, to) = rest.split_once('>').ok_or_else(shape)?;
        let t = Transition {
            command: command.trim(),
            from: from.trim(),
            to: to.trim(),
        };
        if !is_name(t.command) {
            return Err(bad(format!(
                "コマンド「{}」は snake_case の識別子にしてください(予約語・台本の語は使えません)",
                t.command
            )));
        }
        if HELPERS.contains(&t.command) {
            return Err(bad(format!(
                "コマンド「{}」は、生成するコードの関数の名前と重なります",
                t.command
            )));
        }
        for s in [t.from, t.to] {
            if !states.contains(&s) {
                return Err(bad(format!("状態「{s}」は states にありません")));
            }
        }
        if table
            .iter()
            .any(|x| x.command == t.command && x.from == t.from)
        {
            return Err(bad(format!(
                "{} の {} からの遷移が2つあります",
                t.command, t.from
            )));
        }
        table.push(t);
    }
    if table.is_empty() {
        return Err(bad("遷移を1つ以上書いてください".into()));
    }
    Ok(table)
}
