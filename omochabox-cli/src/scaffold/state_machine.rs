//! The scaffold of a state machine: reads the parameters (the list of states and the table of transitions) and makes the
//! values for the templates.

use super::names::{camel, is_name};
use super::Error;
use crate::lang::{pick, tr};

/// Functions that the template calls from the command functions (a command with such a name would shadow them)
const HELPERS: &[&str] = &["moved", "ignored"];

/// One transition: the command `command` moves from `from` to `to`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Transition<'a> {
    command: &'a str,
    from: &'a str,
    to: &'a str,
}

/// A state machine read from the parameters. The initial state is `states[0]`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Machine<'a> {
    states: Vec<&'a str>,
    table: Vec<Transition<'a>>,
    /// The names of the commands, in the order they appear in the table, without duplicates
    commands: Vec<&'a str>,
}

fn bad(name: &str, reason: String) -> Error {
    Error::BadParam {
        name: name.into(),
        reason,
    }
}

/// The items of a comma-separated list (trimmed; empty items are skipped).
fn items(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').map(str::trim).filter(|s| !s.is_empty())
}

impl<'a> Machine<'a> {
    /// Reads the parameters `states` (`a,b,c`) and `transitions` (`command:from>to,…`).
    pub(super) fn parse(states: &'a str, transitions: &'a str) -> Result<Self, Error> {
        let states = parse_states(states)?;
        let table = parse_transitions(transitions, &states)?;
        let mut commands: Vec<&str> = Vec::new();
        for t in &table {
            if !commands.contains(&t.command) {
                commands.push(t.command);
            }
        }
        distinct("transitions", pick!("commands", "コマンド"), &commands)?;
        Ok(Machine {
            states,
            table,
            commands,
        })
    }

    /// The values for each `{{key}}` of the templates.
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

    /// The transitions of a command, in the order of the table.
    fn rows(&self, command: &str) -> Vec<Transition<'a>> {
        self.table
            .iter()
            .filter(|t| t.command == command)
            .copied()
            .collect()
    }

    /// The variants of `enum State` (with `#[default]` on the initial state).
    fn variants(&self) -> String {
        lines(self.states.iter().enumerate().map(|(i, s)| {
            let default = if i == 0 { "    #[default]\n" } else { "" };
            format!("    /// {s}\n{default}    {},", camel(s))
        }))
    }

    /// The rows of the table `TRANSITIONS` that the test compares with.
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

    /// The functions of the rules, one per command. A command that can move from every state gets no "no effect" arm.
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

    /// The list of commands that `Fuzz` chooses from.
    fn all_commands(&self) -> String {
        lines(
            self.commands
                .iter()
                .map(|c| format!("        Command::{},", camel(c))),
        )
    }

    /// The script, and the last state of the script: one command that has no effect in the initial state (if any), then as many
    /// transitions of the table as can be followed.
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
        return Err(bad(
            "states",
            pick!("write at least two states", "状態を2つ以上書いてください").into(),
        ));
    }
    for s in &states {
        if !is_name(s) {
            return Err(bad(
                "states",
                tr!(
                    "`{s}` must be a snake_case identifier",
                    "「{s}」は snake_case の識別子にしてください"
                ),
            ));
        }
    }
    distinct("states", pick!("states", "状態"), &states)?;
    Ok(states)
}

/// Checks that the names of the variants (CamelCase) do not collide: identical names, but also `a1` and `a_1`.
fn distinct(param: &str, what: &str, names: &[&str]) -> Result<(), Error> {
    for (i, name) in names.iter().enumerate() {
        if let Some(other) = names[..i].iter().find(|n| camel(n) == camel(name)) {
            return Err(bad(
                param,
                tr!(
                    "the {what} `{other}` and `{name}` give the same variant name ({})",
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
        let shape = || {
            bad(tr!(
                "`{item}` must have the form command:from>to",
                "「{item}」は コマンド:前>後 の形にしてください"
            ))
        };
        let (command, rest) = item.split_once(':').ok_or_else(shape)?;
        let (from, to) = rest.split_once('>').ok_or_else(shape)?;
        let t = Transition {
            command: command.trim(),
            from: from.trim(),
            to: to.trim(),
        };
        if !is_name(t.command) {
            return Err(bad(tr!(
                "the command `{}` must be a snake_case identifier (not a keyword or a word of scripts)", "コマンド「{}」は snake_case の識別子にしてください(予約語・台本の語は使えません)",
                t.command
            )));
        }
        if HELPERS.contains(&t.command) {
            return Err(bad(tr!(
                "the command `{}` collides with a function name in the generated code",
                "コマンド「{}」は、生成するコードの関数の名前と重なります",
                t.command
            )));
        }
        for s in [t.from, t.to] {
            if !states.contains(&s) {
                return Err(bad(tr!(
                    "the state `{s}` is not in states",
                    "状態「{s}」は states にありません"
                )));
            }
        }
        if table
            .iter()
            .any(|x| x.command == t.command && x.from == t.from)
        {
            return Err(bad(tr!(
                "`{}` has two transitions from `{}`",
                "{} の {} からの遷移が2つあります",
                t.command,
                t.from
            )));
        }
        table.push(t);
    }
    if table.is_empty() {
        return Err(bad(pick!(
            "write at least one transition",
            "遷移を1つ以上書いてください"
        )
        .into()));
    }
    Ok(table)
}
