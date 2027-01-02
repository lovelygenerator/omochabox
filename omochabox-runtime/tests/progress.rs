//! 進行の状態(`#[rule(status)]`)を使う外周: 台本の `advance`、決着の後の打ち切り、`Fuzz::stop_on_finished`。

use omochabox::Status;
use omochabox_runtime::cli::Entry;
use omochabox_runtime::progress::{advance, ADVANCE_LIMIT};
use omochabox_runtime::testing::Fuzz;
use omochabox_runtime::{DebugText, Format, Runtime, ValueRuntime};

/// n が 4 の倍数なら入力待ち、10 以上で決着。毎ステップ n が 1 増える。
#[derive(Clone, PartialEq, Debug)]
pub struct Game {
    n: u32,
}

impl Default for Game {
    fn default() -> Self {
        Game { n: 1 }
    }
}

pub type Outcome = omochabox::Outcome<Game, u32>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 入力待ちを解く操作(n を 1 進める)。
    #[rule(command)]
    pub fn ack(state: Game) -> Outcome {
        Outcome::only_event(Game { n: state.n + 1 }, 100)
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Game) -> Outcome {
        Outcome::only_event(Game { n: state.n + 1 }, state.n + 1)
    }

    #[rule(status)]
    pub fn status(state: &Game) -> Status {
        if state.n >= 10 {
            Status::finished("done")
        } else if state.n % 4 == 0 {
            Status::awaiting()
        } else {
            Status::Running
        }
    }
}

/// `#[rule(status)]` を宣言しない、同じルール。
#[omochabox::rules]
pub mod nostatus {
    use super::*;

    #[rule(command)]
    pub fn ack(state: Game) -> Outcome {
        Outcome::only_event(Game { n: state.n + 1 }, 100)
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Game) -> Outcome {
        Outcome::only_event(Game { n: state.n + 1 }, state.n + 1)
    }
}

// 宣言の有無はマクロが定数で教える
const _: () = {
    use omochabox::RuleSet;
    assert!(rules::Rules::HAS_STATUS && !nostatus::Rules::HAS_STATUS);
};

type Text = DebugText<rules::Rules>;
const WITH: Entry = Entry::new::<Text>("game");
const WITHOUT: Entry = Entry::new::<DebugText<nostatus::Rules>>("game");

const SCRIPT: &str = "advance\nack\nadvance\nack\nadvance\nstep 3\nshow\n";

#[test]
fn advanceは入力待ちか決着まで進み_決着はログに1度だけ出る() {
    omochabox::Lang::En.set();
    let log = WITH.render(SCRIPT, Format::Text).unwrap();
    // n: 1 →(advance)→ 4 →(ack)→ 5 →(advance)→ 8 →(ack)→ 9 →(advance)→ 10 で決着
    assert_eq!(log.matches("■ finished: done").count(), 1, "{log}");
    // 決着の後の step 3 は何もしない: ステップの行も出ない
    let after = log.split("■ finished: done").nth(1).unwrap();
    let stepped = after
        .lines()
        .any(|l| l.starts_with("[step") && !l.contains(" > "));
    assert!(!stepped, "決着の後に step が進んだ:\n{log}");
    assert!(after.contains("Game { n: 10 }"), "{log}");
}

#[test]
fn jsonlにはfinishedの行が出る() {
    let log = WITH.render(SCRIPT, Format::JsonLines).unwrap();
    let finished: Vec<&str> = log
        .lines()
        .filter(|l| l.contains(r#""type":"finished""#))
        .collect();
    assert_eq!(finished.len(), 1);
    assert!(finished[0].contains(r#""result":"done""#));
}

#[test]
fn 進行の状態を宣言しないルール集合では_決着を待つ行は読み込みで行番号つきのエラー() {
    let error = WITHOUT.render("show\nadvance\n", Format::Text).unwrap_err();
    assert_eq!(error.line, 2);
    assert!(
        error.message.contains("#[rule(status)]"),
        "{}",
        error.message
    );
    let error = WITHOUT
        .render("step 1\nack\nstep until finished max 9\n", Format::Text)
        .unwrap_err();
    assert_eq!(error.line, 3);
    assert!(error.message.contains("step until finished"));
}

#[test]
fn 進行の状態を宣言しなければ従来どおり_決着の後も進む() {
    let log = WITHOUT.render("step 12\n", Format::Text).unwrap();
    assert!(log.contains("[step  12]"));
    assert!(!log.contains("finished"));
}

#[test]
fn advance関数は入力待ちで止まり_すでに止まっていれば進めない() {
    let mut rt = ValueRuntime::<rules::Rules>::default();
    let status = advance::<rules::Rules, _>(&mut rt, ADVANCE_LIMIT, |_, _| {}).unwrap();
    assert_eq!((status, rt.tick()), (Status::awaiting(), 3));
    let again = advance::<rules::Rules, _>(&mut rt, ADVANCE_LIMIT, |_, _| {}).unwrap();
    assert_eq!((again, rt.tick()), (Status::awaiting(), 3));
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Forever;

// コマンドが1つもない(on_step だけの)ルール集合も宣言できる。
#[omochabox::rules]
pub mod forever {
    use super::*;
    #[rule(on_step, order = 1)]
    pub fn idle(state: Forever) -> omochabox::Outcome<Forever, ()> {
        omochabox::Outcome::unchanged(state)
    }

    #[rule(status)]
    pub fn status(_: &Forever) -> Status {
        Status::Running
    }
}

#[test]
fn 進行が止まらないルールは上限で見つかる() {
    let mut rt = ValueRuntime::<forever::Rules>::default();
    let error = advance::<forever::Rules, _>(&mut rt, 50, |_, _| {}).unwrap_err();
    assert_eq!(error.limit, 50);
}

#[test]
fn fuzzは決着で打ち切り_結果のラベルを返す() {
    let runs = Fuzz::<rules::Rules>::new()
        .seeds(1..=5)
        .steps(1000)
        .command_chance(0, 1)
        .stop_on_finished()
        .run();
    for run in runs {
        assert_eq!(run.result(), Some("done"));
        assert_eq!(run.state, Game { n: 10 });
        // 1 → 10 まで 9 ステップ。打ち切られるので履歴は開始 + 9
        assert_eq!(run.history.len(), 10);
    }
}

#[test]
fn stop_on_finishedを使わなければ手数ぶん流し最後の結果は読める() {
    let runs = Fuzz::<rules::Rules>::new()
        .seeds(1..=1)
        .steps(30)
        .command_chance(0, 1)
        .run();
    // 決着の後も流すが、最後の状態の結果は残る
    assert_eq!(runs[0].result(), Some("done"));
    assert_eq!(runs[0].state, Game { n: 31 });
}
