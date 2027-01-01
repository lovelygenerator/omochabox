//! シナリオ(台本)の読み込み。どのルール集合にも使える汎用の書式。
//!
//! 書式(1行1操作。`#` 以降はコメント):
//! ```text
//! <コマンド名> [引数...]     # コマンドを適用(名前は #[rule(command)] の関数名)
//! step [N]                   # N ステップ進める(`turn` も同じ。省略時は1)
//! show                       # 現在の状態を表示
//! advance                    # 入力待ちか決着まで進める(ルール集合が `#[rule(status)]` を宣言しているとき)
//! @<T> <上のどれか>          # 先に T ステップ目まで進めてから行う(T は減らせない)
//! @+<N> <上のどれか>         # 先に今から N ステップ進めてから行う(相対)
//! step until finished max N  # 決着まで進める(`max` 必須。超えるとエラー。`#[rule(status)]` が要る)
//! step until awaiting max N  # 入力待ちか決着まで進める(`advance` の上限つき。`#[rule(status)]` が要る)
//! step until clock T max N   # ゲームの時刻が T 以上・入力待ち・決着のどれかまで進める
//!                            # (`#[rule(status)]` と `#[rule(clock)]` が要る)
//! repeat N … end             # 間の行を N 回繰り返す(ブロックの入れ子なし)
//! repeat N <操作>            # 1行の操作を N 回繰り返す(`def` やブロックの中にも書ける)
//! def 名前 … end / call 名前 # 行の束を定義して呼ぶ(引数なし。`call` は `def` より後)
//! ```
//! 台本の先頭(最初の操作より前)には、台本の扱いの指定を書ける。どれも1回だけで、読むときはコメントと同じ([`header`]):
//! ```text
//! #!from 名前                # 開始局面を選ぶ(`Starts` を登録したとき)
//! #!as 役割                  # その役割から見たログにする(`Entry::with_roles` で登録したとき)
//! #!format text|jsonl|brief  # ログの形式
//! #!quiet                    # 細かい出来事(`Narrate::minor`)をログから省く
//! ```
//! `#!as` / `#!format` は、CLI の `--as` / `--format` を付けなかったときと `Entry::run` に効く。
//! `repeat` / `def` / `call` / `@+N` は読むときに展開され、中身は平らなコマンド列になる
//! (`Recorded` / `replay` / ログの正本は変わらない)。組み込みの語はゲームのコマンド名にできない
//! (`save` / `load` などの未実装の語は予約しない)。展開後は最大
//! [`MAX_EXPANDED_LINES`] 行。繰り返した行は [`Line::iteration`] に何回目かを持つ。
//!
//! ターン制は `step`/`turn` で、リアルタイム(ティック制)は `@T` で書くと読みやすい。
//! 空白などを含む引数は `"…"` で囲む(中では `\"` と `\\` でエスケープ。改行は `\n` / `\r`)。区切り方は
//! `omochabox::split_line` で、`format_command` の出力と往復できる。

use std::fmt;

use omochabox::{quote_arg, split_line, RuleSet};

use crate::report::Format;

#[derive(Clone, PartialEq, Eq, Debug)]
/// 台本の書式エラー(行番号つき)。項目は後から増えうる(`non_exhaustive`)
#[non_exhaustive]
pub struct ScenarioError {
    /// エラーのあった行(1始まり)
    pub line: usize,
    /// エラーの内容
    pub message: String,
}

impl fmt::Display for ScenarioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}行目: {}", self.line, self.message)
    }
}

impl std::error::Error for ScenarioError {}

#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
/// 台本の1行が表す操作
pub enum Action<C> {
    /// コマンドを与える
    Command(C),
    /// 指定した数だけステップを進める
    Step(u64),
    /// 状態を表示する
    Show,
    /// 入力待ちか決着まで進める(`#[rule(status)]` が要る)
    Advance,
    /// 決着するまで1ステップずつ進める。最大のステップ数(`max`)は必須で、超えるとエラー
    StepUntilFinished(u64),
    /// 入力待ちか決着まで1ステップずつ進める(`step until awaiting max N`)。`max` を超えるとエラー
    StepUntilAwaiting(u64),
    /// ゲームの時刻(`RuleSet::clock`)が `clock` 以上になるか、入力待ちか決着まで1ステップずつ進める
    /// (`step until clock T max N`)。`max` を超えるとエラー
    StepUntilClock {
        /// 止まるゲームの時刻
        clock: u64,
        /// 最大のステップ数
        max: u64,
    },
}

#[derive(Clone, PartialEq, Debug)]
/// 台本の1行。項目は後から増えうる(`non_exhaustive`。読むだけで、作るのは [`parse`])
#[non_exhaustive]
pub struct Line<C> {
    /// ソース上の行番号(1始まり)
    pub number: usize,
    /// `@T` の指定(先にこのステップまで進める)
    pub at: Option<u64>,
    /// ログに出す操作の表記
    pub text: String,
    /// この行の操作
    pub action: Action<C>,
    /// `repeat` で繰り返した行なら (何回目, 回数)。1始まり。入れ子のときは内側の `repeat`
    pub iteration: Option<(u64, u64)>,
}

/// 展開後の行数の上限。`repeat` の掛け算で台本が膨らみすぎるのを止める。
pub const MAX_EXPANDED_LINES: usize = 100_000;

/// 展開前の1行(語に区切り済み)
/// 台本の先頭の指定。どれも最初の操作より前に1回だけ書ける。値は (行番号, 値)。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub struct Header {
    /// `#!from 名前`: 開始局面の名前
    pub from: Option<(usize, String)>,
    /// `#!as 役割`: ログを見る役割の名前(`Visibility::Role` の表記)
    pub role: Option<(usize, String)>,
    /// `#!format text|jsonl|brief`: ログの形式
    pub format: Option<(usize, Format)>,
    /// `#!quiet`: 細かい出来事(`Narrate::minor`)をログから省く
    pub quiet: bool,
}

/// 台本の先頭の指定(`#!from` / `#!as` / `#!format` / `#!quiet`)を読む。
///
/// 指定は、最初の操作の行より前に、それぞれ1回だけ書ける(コメントと空行は前にあってよい)。
/// 知らない `#!語` はエラー(打ち間違いの検出)。ほかの読み込み(`parse`)からはコメントに見える。
///
/// # Errors
///
/// 知らない `#!語`、同じ指定の2回目、操作の後の指定、値を読めない指定のとき。エラーは行番号つき。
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
                    "`#!` の後に指定(from / as / format / quiet)を書いてください".to_string(),
                ));
            };
            if !rest.starts_with(word) {
                return Err(error(format!("`#!` と `{word}` の間に空白は置けません")));
            }
            if operations_started {
                return Err(error(format!(
                    "`#!{word}` は最初の操作より前に書いてください"
                )));
            }
            let twice = || error(format!("`#!{word}` は1回だけ書けます"));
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
                            return Err(error(format!(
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
                ("from", _) => return Err(error("書式は `#!from 名前` です".to_string())),
                ("as", _) => return Err(error("書式は `#!as 役割` です".to_string())),
                ("format", _) => {
                    return Err(error("書式は `#!format text|jsonl|brief` です".to_string()))
                }
                ("quiet", _) => return Err(error("`#!quiet` は引数を取りません".to_string())),
                _ => {
                    return Err(error(format!(
                        "`#!{word}` という指定はありません(from / as / format / quiet)"
                    )))
                }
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

/// 台本の行。Windows のエディタなどが先頭に付ける BOM は読み飛ばす。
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

/// `body` を `n` 回 `out` に足す。各行に (何回目, n) を付ける(内側の `repeat` で付いていればそのまま)。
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
            message: format!(
                "展開すると {MAX_EXPANDED_LINES} 行を超えます(repeat の回数を減らしてください)"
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
        message: format!("繰り返し回数「{}」は数値ではありません", line.tokens[1]),
    })
}

/// 1行の `repeat N <操作>` か(ブロックの `repeat N` は2語)。
fn is_one_line_repeat(tokens: &[String]) -> bool {
    tokens[0] == "repeat" && tokens.len() > 2
}

/// `def` で定義した束(名前 → 展開済みの行)。
type Defs = std::collections::HashMap<String, Vec<Raw>>;

fn fail(line: usize, message: String) -> ScenarioError {
    ScenarioError { line, message }
}

/// `repeat` / `def` / `call` を展開して、平らな行の列にする。行番号は元のソースの行を指す。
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
                    "`end` に対応する `repeat` / `def` がありません".to_string(),
                ))
            }
            "call" => expand_call(&line, defs, &mut out)?,
            _ => {
                if out.len() >= MAX_EXPANDED_LINES {
                    return Err(fail(
                        line.number,
                        format!("展開すると {MAX_EXPANDED_LINES} 行を超えます"),
                    ));
                }
                out.push(line)
            }
        }
    }
    Ok(out)
}

/// 1行の `repeat N <操作>`。後ろの操作(`call` も可)を展開して N 回足す。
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
            format!("1行の `repeat` の中に `{inner}` は書けません"),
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

/// ブロックの `repeat N` / `def 名前` の、対応する `end` までの行を取り出す(入れ子なし)。
fn take_block(line: &Raw, iter: &mut impl Iterator<Item = Raw>) -> Result<Vec<Raw>, ScenarioError> {
    let head = line.tokens[0].as_str();
    let is_repeat = head == "repeat";
    if line.tokens.len() != 2 {
        let usage = if is_repeat {
            "書式は `repeat N` です"
        } else {
            "書式は `def 名前` です"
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
                        "`def` の中に `call` は書けません".to_string(),
                    ));
                }
                body.push(inner)
            }
            "repeat" | "def" => {
                return Err(fail(
                    inner.number,
                    format!(
                        "`{}` の中に `{}` は書けません(入れ子なし)",
                        head, inner.tokens[0]
                    ),
                ))
            }
            "call" if !is_repeat => {
                return Err(fail(
                    inner.number,
                    "`def` の中に `call` は書けません".to_string(),
                ))
            }
            _ => body.push(inner),
        }
    }
    Err(fail(
        line.number,
        format!("`{head}` に対応する `end` がありません"),
    ))
}

/// `def 名前` の束を登録する。予約語の名前と、同じ名前の2回目はエラー。
fn define(line: &Raw, body: Vec<Raw>, defs: &mut Defs) -> Result<(), ScenarioError> {
    let name = line.tokens[1].clone();
    if is_keyword(&name) {
        return Err(fail(
            line.number,
            format!("`{name}` は予約語なので束の名前にできません"),
        ));
    }
    if defs.insert(name.clone(), body).is_some() {
        return Err(fail(line.number, format!("束「{name}」は定義済みです")));
    }
    Ok(())
}

/// `call 名前`: 定義済みの束の行を足す。
fn expand_call(line: &Raw, defs: &Defs, out: &mut Vec<Raw>) -> Result<(), ScenarioError> {
    if line.tokens.len() != 2 {
        return Err(fail(line.number, "書式は `call 名前` です".to_string()));
    }
    let Some(body) = defs.get(&line.tokens[1]) else {
        return Err(fail(
            line.number,
            format!(
                "束「{}」は未定義です(`def` は `call` より前に書く)",
                line.tokens[1]
            ),
        ));
    };
    if out.len() + body.len() > MAX_EXPANDED_LINES {
        return Err(fail(
            line.number,
            format!("展開すると {MAX_EXPANDED_LINES} 行を超えます"),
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

/// `@T` / `@+N`(`@` の後ろの `word`)で進める先のステップ。`planned` はこの時点のステップ(不明なら `None`)。
fn target_step(word: &str, planned: Option<u64>) -> Result<u64, String> {
    if let Some(rel) = word.strip_prefix('+') {
        let Some(planned) = planned else {
            return Err("`advance` / `step until` の後は、ステップ数が不定なので `@+N` は使えません(`@T` を使う)"
                .to_string());
        };
        let n: u64 = rel
            .parse()
            .map_err(|_| format!("`@+{rel}` のステップ数が数値ではありません"))?;
        return planned.checked_add(n).ok_or_else(|| too_many(n));
    }
    let t: u64 = word
        .parse()
        .map_err(|_| format!("`@{word}` のステップ数が数値ではありません"))?;
    match planned {
        Some(planned) if t < planned => {
            Err(format!("@{t} は、この時点のステップ({planned})より前です"))
        }
        _ => Ok(t),
    }
}

fn too_many(n: u64) -> String {
    format!("ステップ数の合計が大きすぎます({n} を足せません)")
}

/// シナリオを読む。書式エラーは行番号つきで返す。
///
/// `repeat` / `def` / `call` / `@+N` は読む時点で展開され、返す列は平らなコマンド列になる。
///
/// # Errors
///
/// 書式の誤り(`repeat` / `def` の対応・`@T` の逆行・`max` のない `step until` など)、知らないコマンド、
/// 引数の誤り、展開後の行数の上限を超えたとき。エラーは行番号つき。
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
                const USAGE: &str =
                    "書式は `step until finished max N` / `step until awaiting max N` / \
                                     `step until clock T max N` です(`max` は必須)";
                let number = |word: &str, what: &str| {
                    word.parse::<u64>()
                        .map_err(|_| error(format!("{what}の値「{word}」は数値ではありません")))
                };
                let action = match tokens[2..] {
                    ["finished", "max", max] => Action::StepUntilFinished(number(max, "`max` ")?),
                    ["awaiting", "max", max] => Action::StepUntilAwaiting(number(max, "`max` ")?),
                    ["clock", t, "max", max] => Action::StepUntilClock {
                        clock: number(t, "時刻")?,
                        max: number(max, "`max` ")?,
                    },
                    _ => return Err(error(USAGE.to_string())),
                };
                known = false;
                action
            }
            "step" | "turn" => {
                let n = match tokens.len() {
                    1 => 1,
                    2 => tokens[1].parse().map_err(|_| {
                        error(format!("ステップ数「{}」は数値ではありません", tokens[1]))
                    })?,
                    _ => return Err(error(format!("書式は `{} [N]` です", tokens[0]))),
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

/// 台本を展開して、平らな台本のテキストにする(`repeat` / `def` / `call` / `@+N` を残さない)。
/// `@+N` は絶対の `@T` に直る。そのままもう一度 `parse` しても同じ列になる。
///
/// # Errors
///
/// [`parse`] と [`header`] と同じ。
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

/// 台本から「何ステップ目に・どのコマンドを」だけを取り出す(描画側で再生するとき用)。
/// `step` は時間を進めるだけなので、ステップ数の計算にだけ使う。`show` は無視する。
///
/// # Errors
///
/// [`parse`] と同じ。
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
                    message: "advance と step until はステップ数が状態で決まるので、\
                              コマンドの取り出しには使えません"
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
        let err = |src: &str| parse::<note::Rules>(src).unwrap_err();
        assert_eq!(err("repeat 2\nwrite a\n").line, 1); // end がない
        assert_eq!(err("end\n").line, 1);
        assert_eq!(err("repeat 2\nrepeat 2\nend\nend\n").line, 2); // 入れ子
        assert_eq!(err("call nothing\n").line, 1); // 未定義
        assert_eq!(err("def a\nend\ndef a\nend\n").line, 3); // 二重定義
        assert_eq!(err("step until finished\n").line, 1); // max がない
        assert!(err("step\n@+x step\n").message.contains("数値"));
    }

    #[test]
    fn 未実装の語は予約せず_ふつうのコマンド名として読む() {
        // note にはないコマンドなので「不明」のエラーになる(予約語のエラーではない)
        for word in ["save", "load", "as", "include", "seed"] {
            let e = parse::<note::Rules>(&format!("{word} x\n")).unwrap_err();
            assert!(e.message.contains("不明"), "{word}: {e}");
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
        let max = u64::MAX;
        for source in [
            format!("@{max} write a\nstep 1\n"),
            format!("@{max} write a\n@+1 write b\n"),
        ] {
            let e = parse::<note::Rules>(&source).unwrap_err();
            assert_eq!(e.line, 2);
            assert!(e.message.contains("大きすぎます"), "{e}");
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
