//! `*.rule.yomi` を動かすコマンド `omochabox-yomi` の中身。
//!
//! 使い方は `omochabox-yomi`(引数なし)で出る。言葉は環境変数 `OMOCHABOX_LANG` に従う。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::panic::{self, AssertUnwindSafe};
use std::process::ExitCode;
use std::rc::Rc;

use omochabox::{__pick as pick, __tr as tr, RuleSet};
use omochabox_runtime::{scenario, Format};

use super::run::Loaded;
use super::{fuzz, lower, run, Failure, Game, Rules};

/// 何をするか。
enum Action {
    /// コンパイルして、宣言の一覧を出す
    Describe,
    /// 方言を変換した後の yomi を出す
    Core,
    /// 台本を流す(`expand` なら、展開した台本を出すだけ)
    Play { scenario: String, expand: bool },
    /// ランダムな操作列で確かめる
    Fuzz(FuzzArgs),
}

struct FuzzArgs {
    seeds: u64,
    moves: usize,
    ints: RangeInclusive<i64>,
}

struct Args {
    rules: String,
    action: Action,
    format: Option<Format>,
}

/// コマンドラインの引数を読んで動かす。終了コードは、0 = 成功、1 = ルール・台本の誤り、2 = 使い方の誤り。
pub fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(args) = parse(&args) else {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    };
    match act(&args) {
        Ok(text) => print_out(&text),
        Err(e) => {
            eprintln!("{}", e.trim_end());
            ExitCode::FAILURE
        }
    }
}

/// 標準出力に書く。受け手が先に閉じた(`| head` など)のは、失敗にしない。
fn print_out(text: &str) -> ExitCode {
    let mut out = io::stdout().lock();
    match writeln!(out, "{}", text.trim_end_matches('\n')).and_then(|()| out.flush()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            eprintln!(
                "{}",
                tr!(
                    "cannot write to standard output: {e}",
                    "標準出力に書けません: {e}"
                )
            );
            ExitCode::FAILURE
        }
        _ => ExitCode::SUCCESS,
    }
}

fn usage() -> &'static str {
    pick!(
        "usage: omochabox-yomi <rules.rule.yomi>   (check the rules and list the commands)
       omochabox-yomi <rules.rule.yomi> --commands [--format jsonl]   (the same; jsonl prints one line of JSON)
       omochabox-yomi <rules.rule.yomi> <script.scn> [--format text|jsonl|brief]   (run a script and print the log)
       omochabox-yomi <rules.rule.yomi> <script.scn> --expand   (print the expanded, flat script)
       omochabox-yomi <rules.rule.yomi> --fuzz [--seeds 100] [--moves 100] [--ints -1..9]
           (try random commands and look for runtime errors; --ints is the range of int arguments, both ends included)
       omochabox-yomi <rules.rule.yomi> --core   (print the yomi that the rules are converted to)",
        "使い方: omochabox-yomi <ルール.rule.yomi>   (ルールを確かめ、コマンドの一覧を出す)
        omochabox-yomi <ルール.rule.yomi> --commands [--format jsonl]   (同じ。jsonl なら JSON の1行)
        omochabox-yomi <ルール.rule.yomi> <台本.scn> [--format text|jsonl|brief]   (台本を流してログを出す)
        omochabox-yomi <ルール.rule.yomi> <台本.scn> --expand   (展開後の平らな台本を出す)
        omochabox-yomi <ルール.rule.yomi> --fuzz [--seeds 100] [--moves 100] [--ints -1..9]
            (ランダムなコマンドで実行時エラーを探す。--ints は整数の引数の範囲で、両端を含む)
        omochabox-yomi <ルール.rule.yomi> --core   (変換後の yomi を出す)"
    )
}

/// 読めなければ `None`(使い方を出す)。
fn parse(args: &[String]) -> Option<Args> {
    let (mut paths, mut format) = (Vec::new(), None);
    let (mut commands, mut core, mut expand, mut fuzz) = (false, false, false, false);
    let (mut seeds, mut moves, mut ints) = (None, None, None);
    let mut args = args.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        match arg {
            "--commands" => commands = true,
            "--core" => core = true,
            "--expand" => expand = true,
            "--fuzz" => fuzz = true,
            "--seeds" => seeds = Some(args.next()?.parse().ok()?),
            "--moves" => moves = Some(args.next()?.parse().ok()?),
            "--ints" => {
                let (from, to) = args.next()?.split_once("..")?;
                let range = from.parse().ok()?..=to.parse().ok()?;
                ints = Some(range).filter(|r: &RangeInclusive<i64>| !r.is_empty());
                ints.as_ref()?;
            }
            "--format" => {
                format = Some(match args.next()? {
                    "text" => Format::Text,
                    "jsonl" => Format::JsonLines,
                    "brief" => Format::Brief,
                    _ => return None,
                })
            }
            path if !path.starts_with("--") => paths.push(path.to_string()),
            _ => return None,
        }
    }
    let mut paths = paths.into_iter();
    let (rules, scenario) = (paths.next()?, paths.next());
    let fuzz_only = seeds.is_some() || moves.is_some() || ints.is_some();
    let action = match (scenario, commands, core, fuzz) {
        (Some(scenario), false, false, false) => Action::Play { scenario, expand },
        (None, _, false, false) => Action::Describe,
        (None, false, true, false) => Action::Core,
        (None, false, false, true) => Action::Fuzz(FuzzArgs {
            seeds: seeds.unwrap_or(100),
            moves: moves.unwrap_or(100),
            ints: ints.unwrap_or(-1..=9),
        }),
        _ => return None,
    };
    // 効かない指定は、黙って無視せずに断る
    let unused = paths.next().is_some()
        || fuzz_only && !fuzz
        || expand && !matches!(action, Action::Play { .. })
        || format.is_some() && !matches!(action, Action::Play { .. } | Action::Describe);
    (!unused).then_some(Args {
        rules,
        action,
        format,
    })
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|e| tr!("cannot read {path}: {e}", "{path} を読めません: {e}"))
}

fn act(args: &Args) -> Result<String, String> {
    let rules = read(&args.rules)?;
    if let Action::Core = args.action {
        // 変換できないときは、誤りの一覧を出す
        return match lower(&rules) {
            Some(core) => Ok(core),
            None => Err(Game::compile(&args.rules, &rules).err().unwrap_or_default()),
        };
    }
    let game = Rc::new(Game::compile(&args.rules, &rules)?);
    for warning in game.warnings() {
        eprintln!("{warning}");
    }
    match &args.action {
        Action::Describe if args.format == Some(Format::JsonLines) => {
            Ok(game.describe_json(name(&args.rules)))
        }
        Action::Describe | Action::Core => Ok(game.describe()),
        Action::Play { scenario, expand } => {
            let source = read(scenario)?;
            if *expand {
                return Loaded::scope(&game, || scenario::expand::<Rules<Loaded>>(&source))
                    .map_err(|e| format!("{scenario}: {e}"));
            }
            run(&game, &source, args.format).log.map_err(|e| match e {
                Failure::Scenario(e) => format!("{scenario}: {e}"),
                Failure::Rules(e) => format!("{}: {e}", args.rules),
            })
        }
        Action::Fuzz(fuzz) => try_fuzz(&game, fuzz).map_err(|e| format!("{}: {e}", args.rules)),
    }
}

/// ルール集合の名前(ファイル名の、始めの `.` の前)。
fn name(path: &str) -> &str {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    file.split('.').next().unwrap_or(file)
}

/// ランダムな操作列で確かめ、使ったコマンドと結果の数を返す。崩れたら、その理由と再現手順。
fn try_fuzz(game: &Rc<Game>, args: &FuzzArgs) -> Result<String, String> {
    let runs = quiet(|| {
        Loaded::scope(game, || {
            fuzz::<Loaded>(args.ints.clone(), |_, _, _| Ok(()))
                .seeds(1..=args.seeds)
                .steps(args.moves)
                .run()
        })
    })?;
    // 一度も使わなかったコマンドも 0 で出す
    let mut commands: BTreeMap<&str, usize> = game.commands.iter().map(|c| (c.name, 0)).collect();
    let mut results: BTreeMap<String, usize> = BTreeMap::new();
    for run in &runs {
        for (_, command) in &run.commands {
            *commands
                .entry(Rules::<Loaded>::command_name(command))
                .or_default() += 1;
        }
        let result = run.result().map_or_else(
            || pick!("(not finished)", "(決着なし)").to_string(),
            String::from,
        );
        *results.entry(result).or_default() += 1;
    }
    let mut out = tr!(
        "no runtime errors ({} seeds, {} moves each)\n",
        "実行時エラーはありませんでした({} シード、{} 手ずつ)\n",
        args.seeds,
        args.moves
    );
    out.push_str(pick!("commands used:\n", "使ったコマンド:\n"));
    for (name, n) in commands {
        out.push_str(&format!("  {name}: {n}\n"));
    }
    out.push_str(pick!("results:\n", "結果:\n"));
    for (name, n) in results {
        out.push_str(&format!("  {name}: {n}\n"));
    }
    Ok(out)
}

/// `f` が panic したら、その文を `Err` で返す(`Fuzz` は崩れを panic で知らせる。既定の表示は出さない)。
fn quiet<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    thread_local!(static REASON: RefCell<Option<String>> = const { RefCell::new(None) });
    let hook = panic::take_hook();
    panic::set_hook(Box::new(|info| {
        let text = info.payload_as_str().map(String::from);
        REASON.set(Some(text.unwrap_or_else(|| info.to_string())));
    }));
    let result = panic::catch_unwind(AssertUnwindSafe(f));
    panic::set_hook(hook);
    result.map_err(|_| REASON.take().unwrap_or_default())
}
