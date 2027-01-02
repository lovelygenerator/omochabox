//! Reads scenario scripts. The format is the same for every rule set.
//!
//! The format (one operation per line; anything after `#` is a comment):
//! ```text
//! <command> [args...]        # apply a command (the function name of #[rule(command)])
//! step [N]                   # advance N steps (`turn` is the same; 1 if omitted)
//! show                       # display the current state
//! advance                    # run until input is needed or the game ends (needs `#[rule(status)]`)
//! @<T> <any of the above>    # first advance to step T, then do it (T cannot go back)
//! @+<N> <any of the above>   # first advance N steps from here, then do it (relative)
//! step until finished max N  # run until the game ends (`max` is required, exceeding it is an error; needs `#[rule(status)]`)
//! step until awaiting max N  # run until input is needed or the game ends (`advance` with a limit; needs `#[rule(status)]`)
//! step until clock T max N   # run until the in-game time is T or more, input is needed, or the game ends
//!                            # (needs `#[rule(status)]` and `#[rule(clock)]`)
//! repeat N … end             # repeat the lines between N times (blocks do not nest)
//! repeat N <operation>       # repeat one operation N times (also allowed inside `def` and blocks)
//! def name … end / call name # define a group of lines and call it (no arguments; `call` comes after `def`)
//! ```
//! The top of a script, before the first operation, can say how to treat it. Each of these may appear once, and when
//! the script is read they look like comments ([`header`]):
//! ```text
//! #!from name                # choose a starting position (when `Starts` is registered)
//! #!as role                  # make the log as that role sees it (when registered with `Entry::with_roles`)
//! #!format text|jsonl|brief  # the log format
//! #!quiet                    # leave minor events (`Narrate::minor`) out of the log
//! ```
//! `#!as` / `#!format` apply to `Entry::run`, and to the CLI when `--as` / `--format` are not given.
//! `repeat` / `def` / `call` / `@+N` are expanded when the script is read, which leaves a flat list of commands, so
//! `Recorded`, `replay` and the logs are not affected. Built-in words cannot be command names of a game (words that are
//! not implemented, such as `save` / `load`, are not reserved). A script expands to at most
//! [`MAX_EXPANDED_LINES`] lines. [`Line::iteration`] tells which iteration a repeated line is.
//!
//! Scripts read best with `step`/`turn` for turn-based games and with `@T` for real-time (tick-based) ones.
//! Wrap an argument with spaces and the like in `"…"` (inside, escape with `\"` and `\\`; line breaks are `\n` / `\r`).
//! Lines are split by `omochabox::split_line`, so they round-trip with the output of `format_command`.

use omochabox::{__pick as pick, __tr as tr};
use std::fmt;

use omochabox::{quote_arg, split_line, RuleSet};

use crate::report::Format;

#[derive(Clone, PartialEq, Eq, Debug)]
/// An error in a script, with its line number. Fields may be added later (`non_exhaustive`)
#[non_exhaustive]
pub struct ScenarioError {
    /// The line with the error (starting at 1)
    pub line: usize,
    /// What is wrong
    pub message: String,
}

impl fmt::Display for ScenarioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            tr!("line {}: {}", "{}行目: {}", self.line, self.message)
        )
    }
}

impl std::error::Error for ScenarioError {}

#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
/// The operation of one line of a script
pub enum Action<C> {
    /// Gives a command
    Command(C),
    /// Advances the given number of steps
    Step(u64),
    /// Displays the state
    Show,
    /// Runs until input is needed or the game ends (needs `#[rule(status)]`)
    Advance,
    /// Advances step by step until the game ends. The maximum number of steps (`max`) is required, and exceeding it is an
    /// error
    StepUntilFinished(u64),
    /// Advances step by step until input is needed or the game ends (`step until awaiting max N`). Exceeding `max` is an
    /// error
    StepUntilAwaiting(u64),
    /// Advances step by step until the in-game time (`RuleSet::clock`) is `clock` or more, input is needed or the game
    /// ends (`step until clock T max N`). Exceeding `max` is an error
    StepUntilClock {
        /// The in-game time to stop at
        clock: u64,
        /// The maximum number of steps
        max: u64,
    },
}

#[derive(Clone, PartialEq, Debug)]
/// One line of a script. Fields may be added later (`non_exhaustive`; you only read it, and [`parse`] creates it)
#[non_exhaustive]
pub struct Line<C> {
    /// The line number in the source (starting at 1)
    pub number: usize,
    /// `@T`: advance to this step first
    pub at: Option<u64>,
    /// The operation as shown in logs
    pub text: String,
    /// The operation of this line
    pub action: Action<C>,
    /// For a line repeated by `repeat`, (which iteration, how many), starting at 1. If nested, those of the inner `repeat`
    pub iteration: Option<(u64, u64)>,
}

/// The maximum number of lines after expansion. It stops scripts from growing too large by multiplying `repeat`.
pub const MAX_EXPANDED_LINES: usize = 100_000;

/// What the top of a script asks for. Each may appear once, before the first operation. Values are
/// (line number, value).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub struct Header {
    /// `#!from name`: the name of a starting position
    pub from: Option<(usize, String)>,
    /// `#!as role`: the name of the role that sees the log (as `Visibility::Role` is written)
    pub role: Option<(usize, String)>,
    /// `#!format text|jsonl|brief`: the log format
    pub format: Option<(usize, Format)>,
    /// `#!quiet`: leave minor events (`Narrate::minor`) out of the log
    pub quiet: bool,
}

/// 先頭の指定 `#!word` の書き方の誤りの文。知っている語なら書式を、ほかは語の一覧を教える。
fn option_error(word: &str) -> String {
    match word {
        "from" => pick!("the form is `#!from name`", "書式は `#!from 名前` です").to_string(),
        "as" => pick!("the form is `#!as role`", "書式は `#!as 役割` です").to_string(),
        "format" => pick!(
            "the form is `#!format text|jsonl|brief`",
            "書式は `#!format text|jsonl|brief` です"
        )
        .to_string(),
        "quiet" => pick!(
            "`#!quiet` takes no arguments",
            "`#!quiet` は引数を取りません"
        )
        .to_string(),
        _ => tr!(
            "there is no option `#!{word}` (from / as / format / quiet)",
            "`#!{word}` という指定はありません(from / as / format / quiet)"
        ),
    }
}

/// Reads the top of a script (`#!from` / `#!as` / `#!format` / `#!quiet`).
///
/// Each may appear once, before the line of the first operation (comments and blank lines may come first).
/// An unknown `#!word` is an error, to catch typos. To the other reader (`parse`) these lines are comments.
///
/// # Errors
///
/// For an unknown `#!word`, a second use of the same one, one after an operation, or a value that cannot be read.
/// Errors have a line number.
pub fn header(source: &str) -> Result<Header, ScenarioError> {
    let mut header = Header::default();
    let mut quiet_line: Option<usize> = None;
    let mut operations_started = false;
    for (index, raw) in text_lines(source).enumerate() {
        let number = index + 1;
        let trimmed = raw.trim();
        if let Some(rest) = trimmed.strip_prefix("#!") {
            let error = |message: String| ScenarioError {
                line: number,
                message,
            };
            let words: Vec<&str> = rest.split_whitespace().collect();
            let Some((&word, args)) = words.split_first() else {
                return Err(error(
                    pick!(
                        "write an option after `#!` (from / as / format / quiet)",
                        "`#!` の後に指定(from / as / format / quiet)を書いてください"
                    )
                    .to_string(),
                ));
            };
            if !rest.starts_with(word) {
                return Err(error(tr!(
                    "no space is allowed between `#!` and `{word}`",
                    "`#!` と `{word}` の間に空白は置けません"
                )));
            }
            if operations_started {
                return Err(error(tr!(
                    "`#!{word}` must come before the first operation",
                    "`#!{word}` は最初の操作より前に書いてください"
                )));
            }
            let twice = || {
                error(tr!(
                    "`#!{word}` can only be written once",
                    "`#!{word}` は1回だけ書けます"
                ))
            };
            match (word, args) {
                ("from", [name]) => {
                    if header.from.is_some() {
                        return Err(twice());
                    }
                    header.from = Some((number, name.to_string()));
                }
                ("as", [role]) => {
                    if header.role.is_some() {
                        return Err(twice());
                    }
                    header.role = Some((number, role.to_string()));
                }
                ("format", [name]) => {
                    if header.format.is_some() {
                        return Err(twice());
                    }
                    let format = match *name {
                        "text" => Format::Text,
                        "jsonl" => Format::JsonLines,
                        "brief" => Format::Brief,
                        _ => {
                            return Err(error(tr!(
                                "there is no format `{name}` (text / jsonl / brief)",
                                "形式「{name}」はありません(text / jsonl / brief)"
                            )))
                        }
                    };
                    header.format = Some((number, format));
                }
                ("quiet", []) => {
                    if quiet_line.is_some() {
                        return Err(twice());
                    }
                    quiet_line = Some(number);
                    header.quiet = true;
                }
                _ => return Err(error(option_error(word))),
            }
            continue;
        }
        let tokens = split_line(raw).map_err(|e| ScenarioError {
            line: number,
            message: e.to_string(),
        })?;
        if !tokens.is_empty() {
            operations_started = true;
        }
    }
    Ok(header)
}

#[derive(Clone)]
struct Raw {
    number: usize,
    tokens: Vec<String>,
    iteration: Option<(u64, u64)>,
}

/// The lines of a script. Skips the BOM that editors on Windows and the like put at the start.
fn text_lines(source: &str) -> std::str::Lines<'_> {
    source.strip_prefix('\u{feff}').unwrap_or(source).lines()
}

fn raw_lines(source: &str) -> Result<Vec<Raw>, ScenarioError> {
    let mut out = Vec::new();
    for (index, raw) in text_lines(source).enumerate() {
        let number = index + 1;
        let tokens = split_line(raw).map_err(|e| ScenarioError {
            line: number,
            message: e.to_string(),
        })?;
        if !tokens.is_empty() {
            out.push(Raw {
                number,
                tokens,
                iteration: None,
            });
        }
    }
    Ok(out)
}

/// Appends `body` to `out` `n` times. Each line gets (which iteration, n), unless an inner `repeat` already set it.
fn push_repeated(
    out: &mut Vec<Raw>,
    body: &[Raw],
    n: u64,
    line: usize,
) -> Result<(), ScenarioError> {
    if body.is_empty() {
        return Ok(()); // 足す行がないので、回数が大きくても回さない
    }
    let total = (body.len() as u64).saturating_mul(n);
    if (out.len() as u64).saturating_add(total) > MAX_EXPANDED_LINES as u64 {
        return Err(ScenarioError {
            line,
            message: tr!(
                "the script expands to more than {MAX_EXPANDED_LINES} lines (use a smaller repeat count)", "展開すると {MAX_EXPANDED_LINES} 行を超えます(repeat の回数を減らしてください)"
            ),
        });
    }
    for i in 1..=n {
        out.extend(body.iter().map(|r| Raw {
            iteration: r.iteration.or(Some((i, n))),
            ..r.clone()
        }));
    }
    Ok(())
}

fn repeat_count(line: &Raw) -> Result<u64, ScenarioError> {
    line.tokens[1].parse().map_err(|_| ScenarioError {
        line: line.number,
        message: tr!(
            "the repeat count `{}` is not a number",
            "繰り返し回数「{}」は数値ではありません",
            line.tokens[1]
        ),
    })
}

/// Whether this is a one-line `repeat N <operation>` (the block form `repeat N` has two words).
fn is_one_line_repeat(tokens: &[String]) -> bool {
    tokens[0] == "repeat" && tokens.len() > 2
}

/// Groups defined with `def` (name → expanded lines).
type Defs = std::collections::HashMap<String, Vec<Raw>>;

fn fail(line: usize, message: String) -> ScenarioError {
    ScenarioError { line, message }
}

/// Expands `repeat` / `def` / `call` into a flat list of lines. Line numbers refer to the original source.
fn expand_lines(lines: Vec<Raw>, defs: &mut Defs) -> Result<Vec<Raw>, ScenarioError> {
    let mut out: Vec<Raw> = Vec::new();
    let mut iter = lines.into_iter();
    while let Some(line) = iter.next() {
        match line.tokens[0].as_str() {
            "repeat" if is_one_line_repeat(&line.tokens) => {
                expand_one_line_repeat(line, defs, &mut out)?;
            }
            "repeat" | "def" => {
                let body = take_block(&line, &mut iter)?;
                // 中の call と1行の repeat を展開
                let body = expand_lines(body, defs)?;
                if line.tokens[0] == "repeat" {
                    let n = repeat_count(&line)?;
                    push_repeated(&mut out, &body, n, line.number)?;
                } else {
                    define(&line, body, defs)?;
                }
            }
            "end" if line.tokens.len() == 1 => {
                return Err(fail(
                    line.number,
                    pick!(
                        "`end` without a matching `repeat` / `def`",
                        "`end` に対応する `repeat` / `def` がありません"
                    )
                    .to_string(),
                ))
            }
            "call" => expand_call(&line, defs, &mut out)?,
            _ => {
                if out.len() >= MAX_EXPANDED_LINES {
                    return Err(fail(
                        line.number,
                        tr!(
                            "the script expands to more than {MAX_EXPANDED_LINES} lines",
                            "展開すると {MAX_EXPANDED_LINES} 行を超えます"
                        ),
                    ));
                }
                out.push(line)
            }
        }
    }
    Ok(out)
}

/// A one-line `repeat N <operation>`. Expands the operation (`call` is allowed) and appends it N times.
fn expand_one_line_repeat(
    line: Raw,
    defs: &mut Defs,
    out: &mut Vec<Raw>,
) -> Result<(), ScenarioError> {
    let n = repeat_count(&line)?;
    let inner = &line.tokens[2];
    if matches!(inner.as_str(), "repeat" | "def" | "end") {
        return Err(fail(
            line.number,
            tr!(
                "`{inner}` cannot be used in a one-line `repeat`",
                "1行の `repeat` の中に `{inner}` は書けません"
            ),
        ));
    }
    let body = expand_lines(
        vec![Raw {
            number: line.number,
            tokens: line.tokens[2..].to_vec(),
            iteration: None,
        }],
        defs,
    )?;
    push_repeated(out, &body, n, line.number)
}

/// Takes the lines up to the `end` that matches a block `repeat N` / `def name` (no nesting).
fn take_block(line: &Raw, iter: &mut impl Iterator<Item = Raw>) -> Result<Vec<Raw>, ScenarioError> {
    let head = line.tokens[0].as_str();
    let is_repeat = head == "repeat";
    if line.tokens.len() != 2 {
        let usage = if is_repeat {
            pick!("the form is `repeat N`", "書式は `repeat N` です")
        } else {
            pick!("the form is `def name`", "書式は `def 名前` です")
        };
        return Err(fail(line.number, usage.to_string()));
    }
    let mut body: Vec<Raw> = Vec::new();
    for inner in iter {
        match inner.tokens[0].as_str() {
            "end" if inner.tokens.len() == 1 => return Ok(body),
            "repeat" if is_one_line_repeat(&inner.tokens) => {
                if !is_repeat && inner.tokens[2] == "call" {
                    return Err(fail(
                        inner.number,
                        pick!(
                            "`call` cannot be used inside `def`",
                            "`def` の中に `call` は書けません"
                        )
                        .to_string(),
                    ));
                }
                body.push(inner)
            }
            "repeat" | "def" => {
                return Err(fail(
                    inner.number,
                    tr!(
                        "`{1}` cannot be used inside `{0}` (blocks do not nest)",
                        "`{}` の中に `{}` は書けません(入れ子なし)",
                        head,
                        inner.tokens[0]
                    ),
                ))
            }
            "call" if !is_repeat => {
                return Err(fail(
                    inner.number,
                    pick!(
                        "`call` cannot be used inside `def`",
                        "`def` の中に `call` は書けません"
                    )
                    .to_string(),
                ))
            }
            _ => body.push(inner),
        }
    }
    Err(fail(
        line.number,
        tr!(
            "`{head}` has no matching `end`",
            "`{head}` に対応する `end` がありません"
        ),
    ))
}

/// Registers the group of `def name`. A reserved word, or the same name twice, is an error.
fn define(line: &Raw, body: Vec<Raw>, defs: &mut Defs) -> Result<(), ScenarioError> {
    let name = line.tokens[1].clone();
    if is_keyword(&name) {
        return Err(fail(
            line.number,
            tr!(
                "`{name}` is a reserved word and cannot name a group",
                "`{name}` は予約語なので束の名前にできません"
            ),
        ));
    }
    if defs.insert(name.clone(), body).is_some() {
        return Err(fail(
            line.number,
            tr!(
                "the group `{name}` is already defined",
                "束「{name}」は定義済みです"
            ),
        ));
    }
    Ok(())
}

/// `call name`: appends the lines of a defined group.
fn expand_call(line: &Raw, defs: &Defs, out: &mut Vec<Raw>) -> Result<(), ScenarioError> {
    if line.tokens.len() != 2 {
        return Err(fail(
            line.number,
            pick!("the form is `call name`", "書式は `call 名前` です").to_string(),
        ));
    }
    let Some(body) = defs.get(&line.tokens[1]) else {
        return Err(fail(
            line.number,
            tr!(
                "the group `{}` is not defined (write `def` before `call`)",
                "束「{}」は未定義です(`def` は `call` より前に書く)",
                line.tokens[1]
            ),
        ));
    };
    if out.len() + body.len() > MAX_EXPANDED_LINES {
        return Err(fail(
            line.number,
            tr!(
                "the script expands to more than {MAX_EXPANDED_LINES} lines",
                "展開すると {MAX_EXPANDED_LINES} 行を超えます"
            ),
        ));
    }
    out.extend(body.iter().cloned());
    Ok(())
}

fn is_keyword(name: &str) -> bool {
    matches!(
        name,
        "repeat" | "def" | "call" | "end" | "expand" | "step" | "turn" | "show" | "advance"
    )
}

/// The step to advance to for `@T` / `@+N` (`word` is what follows `@`). `planned` is the step at this point (`None`
/// if unknown).
fn target_step(word: &str, planned: Option<u64>) -> Result<u64, String> {
    if let Some(rel) = word.strip_prefix('+') {
        let Some(planned) = planned else {
            return Err(pick!("`@+N` cannot be used after `advance` / `step until`, because the step count is unknown there (use `@T`)", "`advance` / `step until` の後は、ステップ数が不定なので `@+N` は使えません(`@T` を使う)")
                .to_string());
        };
        let n: u64 = rel.parse().map_err(|_| {
            tr!(
                "the step count of `@+{rel}` is not a number",
                "`@+{rel}` のステップ数が数値ではありません"
            )
        })?;
        return planned.checked_add(n).ok_or_else(|| too_many(n));
    }
    let t: u64 = word.parse().map_err(|_| {
        tr!(
            "the step count of `@{word}` is not a number",
            "`@{word}` のステップ数が数値ではありません"
        )
    })?;
    match planned {
        Some(planned) if t < planned => Err(tr!(
            "@{t} is before the current step ({planned})",
            "@{t} は、この時点のステップ({planned})より前です"
        )),
        _ => Ok(t),
    }
}

fn too_many(n: u64) -> String {
    tr!(
        "the total step count is too large (cannot add {n})",
        "ステップ数の合計が大きすぎます({n} を足せません)"
    )
}

/// Reads a script. Format errors have a line number.
///
/// `repeat` / `def` / `call` / `@+N` are expanded while reading, so the result is a flat list of commands.
///
/// # Errors
///
/// For a format error (an unmatched `repeat` / `def`, `@T` going back, `step until` without `max` and so on), an unknown
/// command, a bad argument, or too many lines after expansion. Errors have a line number.
pub fn parse<R: RuleSet>(source: &str) -> Result<Vec<Line<R::Command>>, ScenarioError> {
    let flat = expand_lines(raw_lines(source)?, &mut Default::default())?;
    let mut lines = Vec::new();
    let mut planned = 0u64; // この行の時点で何ステップ目か
    let mut known = true; // `advance` / `step until` の後は、ステップ数が状態で決まるので不明
    for raw in flat {
        let number = raw.number;
        let iteration = raw.iteration;
        let error = |message: String| ScenarioError {
            line: number,
            message,
        };
        let mut tokens: Vec<&str> = raw.tokens.iter().map(String::as_str).collect();
        let mut at = None;
        if let Some(t) = tokens[0].strip_prefix('@') {
            let t = target_step(t, known.then_some(planned)).map_err(error)?;
            planned = t;
            known = true;
            at = Some(t);
            tokens.remove(0);
            if tokens.is_empty() {
                // `@T` だけの行は「T まで進める」(`@T step 0` と同じ)
                tokens = vec!["step", "0"];
            }
        }
        let action = match tokens[0] {
            "show" if tokens.len() == 1 => Action::Show,
            "advance" if tokens.len() == 1 => {
                known = false;
                Action::Advance
            }
            "step" if tokens.get(1) == Some(&"until") => {
                let usage = pick!(
                    "the form is `step until finished max N` / `step until awaiting max N` / \
                                     `step until clock T max N` (`max` is required)",
                    "書式は `step until finished max N` / `step until awaiting max N` / \
                                     `step until clock T max N` です(`max` は必須)"
                );
                let number = |word: &str, what: &str| {
                    word.parse::<u64>().map_err(|_| {
                        error(tr!(
                            "the {what} value `{word}` is not a number",
                            "{what}の値「{word}」は数値ではありません"
                        ))
                    })
                };
                let action = match tokens[2..] {
                    ["finished", "max", max] => Action::StepUntilFinished(number(max, "`max` ")?),
                    ["awaiting", "max", max] => Action::StepUntilAwaiting(number(max, "`max` ")?),
                    ["clock", t, "max", max] => Action::StepUntilClock {
                        clock: number(t, pick!("clock", "時刻"))?,
                        max: number(max, "`max` ")?,
                    },
                    _ => return Err(error(usage.to_string())),
                };
                known = false;
                action
            }
            "step" | "turn" => {
                let n = match tokens.len() {
                    1 => 1,
                    2 => tokens[1].parse().map_err(|_| {
                        error(tr!(
                            "the step count `{}` is not a number",
                            "ステップ数「{}」は数値ではありません",
                            tokens[1]
                        ))
                    })?,
                    _ => {
                        return Err(error(tr!(
                            "the form is `{} [N]`",
                            "書式は `{} [N]` です",
                            tokens[0]
                        )))
                    }
                };
                planned = match planned.checked_add(n) {
                    Some(sum) => sum,
                    None if known => return Err(error(too_many(n))),
                    None => u64::MAX, // 不明な間は数えても使わない(次の `@T` で決まる)
                };
                Action::Step(n)
            }
            name => Action::Command(
                R::parse_command(name, &tokens[1..]).map_err(|e| error(e.to_string()))?,
            ),
        };
        lines.push(Line {
            number,
            at,
            text: tokens
                .iter()
                .map(|t| quote_arg(t))
                .collect::<Vec<_>>()
                .join(" "),
            action,
            iteration,
        });
    }
    Ok(lines)
}

/// Expands a script into the text of a flat script, without `repeat` / `def` / `call` / `@+N`.
/// `@+N` becomes an absolute `@T`. Reading the result with `parse` gives the same list.
///
/// # Errors
///
/// The same as [`parse`] and [`header`].
pub fn expand<R: RuleSet>(source: &str) -> Result<String, ScenarioError> {
    let mut out = String::new();
    let header = header(source)?;
    if let Some((_, name)) = &header.from {
        out.push_str(&format!("#!from {name}\n"));
    }
    if let Some((_, role)) = &header.role {
        out.push_str(&format!("#!as {role}\n"));
    }
    if let Some((_, format)) = header.format {
        let name = match format {
            Format::Text => "text",
            Format::JsonLines => "jsonl",
            Format::Brief => "brief",
        };
        out.push_str(&format!("#!format {name}\n"));
    }
    if header.quiet {
        out.push_str("#!quiet\n");
    }
    for line in parse::<R>(source)? {
        if let Some(t) = line.at {
            out.push_str(&format!("@{t} "));
        }
        out.push_str(&line.text);
        out.push('\n');
    }
    Ok(out)
}

/// Takes only "at which step, which command" out of a script, for a renderer to replay.
/// `step` only advances time, so it only counts towards the steps. `show` is ignored.
///
/// # Errors
///
/// The same as [`parse`].
pub fn commands<R: RuleSet>(source: &str) -> Result<Vec<(u64, R::Command)>, ScenarioError> {
    let mut out = Vec::new();
    let mut tick = 0;
    for line in parse::<R>(source)? {
        if let Some(t) = line.at {
            tick = t;
        }
        match line.action {
            Action::Command(c) => out.push((tick, c)),
            Action::Step(n) => tick += n,
            Action::Show => {}
            Action::Advance
            | Action::StepUntilFinished(_)
            | Action::StepUntilAwaiting(_)
            | Action::StepUntilClock { .. } => {
                return Err(ScenarioError {
                    line: line.number,
                    message: pick!("the commands cannot be extracted, because the step count of `advance` and `step until` \
                              depends on the state", "advance と step until はステップ数が状態で決まるので、\
                              コマンドの取り出しには使えません")
                        .to_string(),
                })
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omochabox::Outcome;

    #[derive(Clone, PartialEq, Debug, Default)]
    pub struct Note(String);

    #[omochabox::rules]
    pub mod note {
        use super::*;

        #[rule(command)]
        pub fn write(state: Note, text: String) -> Outcome<Note, ()> {
            let _ = state;
            Outcome::unchanged(Note(text))
        }
    }

    #[test]
    fn 引用符で囲んだ引数は空白を含めて1つの引数として読む() {
        let lines = parse::<note::Rules>("@3 write \"a b # c\" # コメント\n").unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].at, Some(3));
        assert_eq!(lines[0].text, r#"write "a b # c""#);
        assert_eq!(
            lines[0].action,
            Action::Command(note::Command::Write {
                text: "a b # c".to_string()
            })
        );
    }

    fn flat(source: &str) -> String {
        expand::<note::Rules>(source).unwrap()
    }

    #[test]
    fn repeat_は間の行をn回の平らな列に展開する() {
        assert_eq!(
            flat("repeat 3\n@+2 write a\nend\n"),
            "@2 write a\n@4 write a\n@6 write a\n"
        );
    }

    #[test]
    fn 相対時刻は直前のステップからの差で絶対時刻に直る() {
        assert_eq!(
            flat("@5 write a\nstep 3\n@+2 write b\n"),
            "@5 write a\nstep 3\n@10 write b\n"
        );
    }

    #[test]
    fn def_と_call_は束を展開し_repeat_の中でも呼べる() {
        let src = "def hit\n@+1 write h\nend\ncall hit\nrepeat 2\ncall hit\nend\n";
        assert_eq!(flat(src), "@1 write h\n@2 write h\n@3 write h\n");
    }

    #[test]
    fn 展開後の台本をもう一度読んでも同じ列になる() {
        let once = flat("repeat 2\n@+2 write a\nend\nstep 1\n");
        assert_eq!(flat(&once), once);
    }

    #[test]
    fn 展開後のコマンドの行番号は元のソースの行を指す() {
        let lines = parse::<note::Rules>("repeat 2\nwrite a\nend\n").unwrap();
        assert_eq!(lines.iter().map(|l| l.number).collect::<Vec<_>>(), [2, 2]);
    }

    #[test]
    fn 一行の_repeat_は操作を_n_回に展開し_def_の中にも書ける() {
        assert_eq!(flat("repeat 3 write a\n"), "write a\nwrite a\nwrite a\n");
        assert_eq!(flat("repeat 2 @+1 write a\n"), "@1 write a\n@2 write a\n");
        let src = "def rest\nrepeat 2 write w\nwrite x\nend\nrepeat 2 call rest\n";
        assert_eq!(flat(src), "write w\nwrite w\nwrite x\n".repeat(2));
        // ブロックの repeat の中にも書ける(掛け算になる)
        assert_eq!(
            flat("repeat 2\nrepeat 2 write a\nend\n"),
            "write a\n".repeat(4)
        );
    }

    #[test]
    fn 繰り返した行は何回目かを持ち_入れ子では内側の回数になる() {
        let it = |src: &str| -> Vec<Option<(u64, u64)>> {
            parse::<note::Rules>(src)
                .unwrap()
                .iter()
                .map(|l| l.iteration)
                .collect()
        };
        assert_eq!(
            it("write a\nrepeat 2 write b\n"),
            [None, Some((1, 2)), Some((2, 2))]
        );
        assert_eq!(
            it("repeat 2\nrepeat 2 write a\nwrite b\nend\n"),
            [
                Some((1, 2)),
                Some((2, 2)),
                Some((1, 2)),
                Some((1, 2)),
                Some((2, 2)),
                Some((2, 2))
            ]
        );
    }

    #[test]
    fn 一行の_repeat_の誤りと展開の上限は行番号つきのエラーになる() {
        let err = |src: &str| parse::<note::Rules>(src).unwrap_err();
        assert_eq!(err("repeat 2 repeat 2 write a\n").line, 1);
        assert_eq!(err("repeat 2 end\n").line, 1);
        assert_eq!(err("repeat x write a\n").line, 1);
        assert_eq!(
            err("def a\nwrite a\nend\ndef b\nrepeat 2 call a\nend\n").line,
            5
        );
        let e = err("write a\nrepeat 400\nrepeat 400 write a\nend\n");
        assert_eq!(e.line, 2);
        assert!(e.message.contains("100000"), "{}", e.message);
    }

    #[test]
    fn 書式の誤りは行番号つきのエラーになる() {
        omochabox::Lang::En.set();
        let err = |src: &str| parse::<note::Rules>(src).unwrap_err();
        assert_eq!(err("repeat 2\nwrite a\n").line, 1); // end がない
        assert_eq!(err("end\n").line, 1);
        assert_eq!(err("repeat 2\nrepeat 2\nend\nend\n").line, 2); // 入れ子
        assert_eq!(err("call nothing\n").line, 1); // 未定義
        assert_eq!(err("def a\nend\ndef a\nend\n").line, 3); // 二重定義
        assert_eq!(err("step until finished\n").line, 1); // max がない
        assert!(err("step\n@+x step\n").message.contains("is not a number"));
    }

    #[test]
    fn 未実装の語は予約せず_ふつうのコマンド名として読む() {
        omochabox::Lang::En.set();
        // note にはないコマンドなので「知らないコマンド」のエラーになる(予約語のエラーではない)
        for word in ["save", "load", "as", "include", "seed"] {
            let e = parse::<note::Rules>(&format!("{word} x\n")).unwrap_err();
            assert!(e.message.contains("unknown command"), "{word}: {e}");
        }
    }

    #[test]
    fn step_until_の止まる条件は3つで_max_は必須() {
        let action = |src: &str| parse::<note::Rules>(src).unwrap().remove(0).action;
        assert_eq!(
            action("step until awaiting max 7\n"),
            Action::StepUntilAwaiting(7)
        );
        assert_eq!(
            action("step until clock 30 max 90\n"),
            Action::StepUntilClock { clock: 30, max: 90 }
        );
        let err = |src: &str| parse::<note::Rules>(src).unwrap_err();
        for bad in [
            "step until awaiting\n",
            "step until clock 30\n",
            "step until clock max 9\n",
            "step until clock x max 9\n",
            "step until noon max 9\n",
        ] {
            assert_eq!(err(bad).line, 1, "{bad}");
        }
        // 状態で決まるので、後の相対時刻とコマンドの取り出しは断る
        for src in ["step until awaiting max 3\n", "step until clock 3 max 3\n"] {
            assert_eq!(err(&format!("{src}@+1 write a\n")).line, 2);
            assert!(commands::<note::Rules>(src).is_err());
        }
    }

    #[test]
    fn step_until_finished_の後は相対時刻を使えない() {
        let src = "step until finished max 10\n@+1 write a\n";
        assert_eq!(parse::<note::Rules>(src).unwrap_err().line, 2);
        assert!(parse::<note::Rules>("step until finished max 10\n@4 write a\n").is_ok());
    }

    #[test]
    fn 引用符が閉じていない行は行番号つきのエラーになる() {
        let error = parse::<note::Rules>("show\nwrite \"abc\n").unwrap_err();
        assert_eq!(error.line, 2);
    }

    #[test]
    fn 中身のない_repeat_は回数が大きくても何も足さずに終わる() {
        assert_eq!(flat("repeat 1000000000000\nend\nwrite a\n"), "write a\n");
        assert_eq!(
            flat("def none\nend\nrepeat 1000000000000 call none\nwrite a\n"),
            "write a\n"
        );
    }

    #[test]
    fn ステップ数の合計が大きすぎる行は行番号つきのエラーになる() {
        omochabox::Lang::En.set();
        let max = u64::MAX;
        for source in [
            format!("@{max} write a\nstep 1\n"),
            format!("@{max} write a\n@+1 write b\n"),
        ] {
            let e = parse::<note::Rules>(&source).unwrap_err();
            assert_eq!(e.line, 2);
            assert!(e.message.contains("too large"), "{e}");
        }
    }

    #[test]
    fn 改行を含む引数も展開した台本を読み直すと元に戻る() {
        let write = |text: &str| Action::Command(note::Command::Write { text: text.into() });
        let line = note::Rules::format_command(&note::Command::Write {
            text: "一行目\r\n二行目".into(),
        });
        let once = flat(&line);
        assert_eq!(once.lines().count(), 1);
        let lines = parse::<note::Rules>(&once).unwrap();
        assert_eq!(lines[0].action, write("一行目\r\n二行目"));
    }

    #[test]
    fn 先頭に_bom_のある台本も読める() {
        assert_eq!(flat("\u{feff}write a\r\n"), "write a\n");
        assert!(header("\u{feff}#!quiet\nwrite a\n").unwrap().quiet);
    }
}
