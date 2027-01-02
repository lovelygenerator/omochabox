//! 台本の `step until awaiting max N` / `step until clock T max N`。
//! 入力待ちの間はゲームの時計が止まるルール集合で、外周のステップ数とずれても時刻で止められることを確かめる。

use omochabox::Status;
use omochabox_runtime::cli::Entry;
use omochabox_runtime::{DebugText, Format};

/// 時計 `clock` は Running の間だけ1ずつ進む。5 の倍数で入力待ちになり(`pick` で解く)、時刻 20 で決着。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Game {
    clock: u64,
    choosing: bool,
}

pub type Outcome = omochabox::Outcome<Game, String>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 選択を終える。選択中でなければ何もしない。
    #[rule(command)]
    pub fn pick(state: Game) -> Outcome {
        if state.choosing {
            Outcome::only_event(
                Game {
                    choosing: false,
                    ..state
                },
                "picked".to_string(),
            )
        } else {
            Outcome::only_event(state, "not_choosing".to_string())
        }
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Game) -> Outcome {
        if state.choosing || state.clock >= 20 {
            return Outcome::unchanged(state);
        }
        let clock = state.clock + 1;
        let choosing = clock % 5 == 0 && clock < 20;
        let event = if choosing { "offered" } else { "ticked" };
        Outcome::only_event(Game { clock, choosing }, format!("{event} {clock}"))
    }

    #[rule(status)]
    pub fn status(state: &Game) -> Status {
        if state.clock >= 20 {
            Status::finished("done")
        } else if state.choosing {
            Status::awaiting()
        } else {
            Status::Running
        }
    }

    #[rule(clock)]
    pub fn clock(state: &Game) -> Option<u64> {
        Some(state.clock)
    }
}

/// 時計を宣言しない同じルール(状態は宣言する)。
#[omochabox::rules]
pub mod noclock {
    use super::*;

    #[rule(command)]
    pub fn pick(state: Game) -> Outcome {
        Outcome::unchanged(state)
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Game) -> Outcome {
        Outcome::unchanged(state)
    }

    #[rule(status)]
    pub fn status(_: &Game) -> Status {
        Status::Running
    }
}

const _: () = {
    use omochabox::RuleSet;
    assert!(rules::Rules::HAS_CLOCK && !noclock::Rules::HAS_CLOCK);
};

const GAME: Entry = Entry::new::<DebugText<rules::Rules>>("game");
const NOCLOCK: Entry = Entry::new::<DebugText<noclock::Rules>>("game");

fn render(src: &str) -> String {
    GAME.render(src, Format::Text).unwrap()
}

#[test]
fn step_until_awaitingは入力待ちで止まり_すでに入力待ちなら進めない() {
    let log = render("step until awaiting max 100\nstep until awaiting max 100\npick\nshow\n");
    assert!(log.contains("offered 5"), "{log}");
    assert!(
        !log.contains("ticked 6"),
        "2回目の step until awaiting が進んだ:\n{log}"
    );
    assert!(log.contains("clock: 5, choosing: false"), "{log}");
}

#[test]
fn step_until_clockは入力待ちで止まり_pickの繰り返しで時刻まで進める() {
    // 時刻 12 まで: 5 と 10 で入力待ちになり、pick で解いて進む。12 に着いた後の pick は選択中でない
    let log = render("repeat 4\nstep until clock 12 max 100\npick\nend\nshow\n");
    assert_eq!(log.matches("picked").count(), 2, "{log}");
    assert!(log.contains("not_choosing"), "{log}");
    assert!(log.contains("clock: 12,"), "{log}");
    assert!(!log.contains("ticked 13"), "{log}");
}

#[test]
fn step_until_clockは決着でも止まる() {
    omochabox::Lang::En.set();
    let log = render("repeat 5\nstep until clock 99 max 100\npick\nend\n");
    assert!(log.contains("■ finished: done"), "{log}");
}

#[test]
fn maxを超えると行番号つきのエラー() {
    let e = GAME
        .render("step\nstep until clock 12 max 3\n", Format::Text)
        .unwrap_err();
    assert_eq!(e.line, 2);
    assert!(e.message.contains("max"), "{}", e.message);
    // 入力待ちの間は時計が止まるが、step until clock は入力待ちで止まるので空回りしない
    let e = GAME
        .render("step until awaiting max 2\n", Format::Text)
        .unwrap_err();
    assert_eq!(e.line, 1);
}

#[test]
fn 時計を宣言しないルール集合では_step_until_clockは読み込みでエラー() {
    let e = NOCLOCK
        .render("pick\nstep until clock 3 max 9\n", Format::Text)
        .unwrap_err();
    assert_eq!(e.line, 2);
    assert!(e.message.contains("#[rule(clock)]"), "{}", e.message);
    // step until awaiting は状態だけで使える
    assert!(NOCLOCK
        .render("step until awaiting max 3\n", Format::Text)
        .is_err_and(|e| e.message.contains("max")));
}
