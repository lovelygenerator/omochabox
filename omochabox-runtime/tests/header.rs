//! 台本の先頭の指定 `#!as` / `#!format` / `#!quiet`と `Entry::run`。

use std::fmt;
use std::str::FromStr;

use omochabox::{Outcome, Scope, Visibility};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::report::{EventOf, StateOf};
use omochabox_runtime::scenario::{expand, header};
use omochabox_runtime::{Format, Narrate, NarrateAs};

#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Seat {
    P1,
    P2,
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    hands: [Vec<u32>; 2],
    ticks: u32,
}

#[derive(Clone, Debug)]
pub enum Event {
    /// 引いた。カードは本人と審判だけ
    Drew { seat: Seat, card: Option<u32> },
    /// 時間が過ぎた(細かい出来事)
    Ticked { n: u32 },
    /// 5 の倍数のティック(細かくない)
    Bell { n: u32 },
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn draw(state: Table, seat: Seat, card: u32) -> Outcome<Table, Event> {
        let mut state = state;
        state.hands[seat as usize].push(card);
        Outcome::only_event(
            state,
            Event::Drew {
                seat,
                card: Some(card),
            },
        )
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Table) -> Outcome<Table, Event> {
        let mut state = state;
        state.ticks += 1;
        let n = state.ticks;
        let mut events = vec![Event::Ticked { n }];
        if n % 5 == 0 {
            events.push(Event::Bell { n });
        }
        Outcome { state, events }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Seat(Seat),
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Role::Seat(s) = self;
        write!(f, "{s}")
    }
}

impl FromStr for Role {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        s.parse::<Seat>()
            .map(Role::Seat)
            .map_err(|_| format!("p1 / p2 のどれか(「{s}」)"))
    }
}

impl Visibility for rules::Rules {
    type Role = Role;

    fn roles(_: &Table) -> Vec<Role> {
        vec![Role::Seat(Seat::P1), Role::Seat(Seat::P2)]
    }

    fn event_scope(event: &Event) -> Scope<Role, Event> {
        match event {
            Event::Drew { seat, .. } => Scope::Redacted {
                full: vec![Role::Seat(*seat)],
                others: Event::Drew {
                    seat: *seat,
                    card: None,
                },
            },
            _ => Scope::All,
        }
    }
}

pub struct Text;

impl Narrate for Text {
    type Rules = rules::Rules;
    const STEP: &'static str = "t";

    fn event(event: &EventOf<Self>) -> String {
        match event {
            Event::Drew {
                seat,
                card: Some(c),
            } => format!("{seat} が {c} を引いた"),
            Event::Drew { seat, card: None } => format!("{seat} が1枚引いた"),
            Event::Ticked { n } => format!("時間 {n}"),
            Event::Bell { n } => format!("鐘 {n}"),
        }
    }

    fn state(state: &StateOf<Self>) -> Vec<String> {
        vec![format!("{:?}", state.hands)]
    }

    fn minor(event: &EventOf<Self>, _: &StateOf<Self>) -> bool {
        matches!(event, Event::Ticked { .. })
    }
}

impl NarrateAs for Text {
    fn state_as(state: &StateOf<Self>, role: &Role) -> Vec<String> {
        let Role::Seat(me) = role;
        vec![format!("{:?}", state.hands[*me as usize])]
    }
}

const ENTRY: Entry = Entry::with_roles::<Text>("cards");

#[test]
fn as_を書いた台本は_run_でその役割から見たログになる() {
    let script = "#!as p1\ndraw p1 3\ndraw p2 9\n";
    let log = ENTRY.run(script).unwrap();
    assert!(log.contains("p1 が 3 を引いた"), "{log}");
    assert!(
        log.contains("p2 が1枚引いた") && !log.contains("9 を引いた"),
        "{log}"
    );
    // render は台本の #!as を見ない(審判)
    let referee = ENTRY.render(script, Format::Text).unwrap();
    assert!(referee.contains("p2 が 9 を引いた"), "{referee}");
}

#[test]
fn format_を書いた台本は_run_でその形式になる() {
    let jsonl = ENTRY.run("#!format jsonl\ndraw p1 3\n").unwrap();
    assert!(jsonl.lines().all(|l| l.starts_with('{')), "{jsonl}");
    let brief = ENTRY.run("#!format brief\nstep 1\ndraw p1 3\n").unwrap();
    let text = ENTRY.run("step 1\ndraw p1 3\n").unwrap();
    assert_eq!(
        text,
        ENTRY.render("step 1\ndraw p1 3\n", Format::Text).unwrap()
    );
    assert!(brief.contains("draw p1 3"), "{brief}");
}

#[test]
fn quiet_は細かい出来事と_それだけのステップの見出しを省く() {
    let script = "#!quiet\nstep 6\ndraw p1 3\n";
    let log = ENTRY.run(script).unwrap();
    assert!(!log.contains("時間"), "{log}");
    assert!(log.contains("鐘 5"), "{log}");
    // 見出しは鐘の鳴ったステップと操作の行だけ
    assert_eq!(
        log.lines().filter(|l| l.starts_with("[t")).count(),
        2,
        "{log}"
    );
    let full = ENTRY.render("step 6\ndraw p1 3\n", Format::Text).unwrap();
    assert!(full.contains("時間 6"), "{full}");
    // jsonl からも省く
    let jsonl = ENTRY.run("#!quiet\n#!format jsonl\nstep 6\n").unwrap();
    assert!(!jsonl.contains("時間"), "{jsonl}");
    // 役割から見たログにも効く
    let as_p2 = ENTRY.run("#!quiet\n#!as p2\nstep 6\n").unwrap();
    assert!(!as_p2.contains("時間") && as_p2.contains("鐘 5"), "{as_p2}");
}

#[test]
fn 先頭の指定は読み取れ_展開しても残る() {
    let script = "# 説明\n#!as p2\n#!format brief\n#!quiet\n\ndraw p1 3\n";
    let h = header(script).unwrap();
    assert_eq!(h.role, Some((2, "p2".to_string())));
    assert_eq!(h.format, Some((3, Format::Brief)));
    assert!(h.quiet);
    let flat = expand::<rules::Rules>(script).unwrap();
    assert_eq!(flat, "#!as p2\n#!format brief\n#!quiet\ndraw p1 3\n");
}

#[test]
fn 先頭の指定の誤りは行番号つきのエラー() {
    omochabox::Lang::En.set();
    let cases = [
        ("#!sa p1\n", 1, "there is no option `#!sa`"),
        ("draw p1 1\n#!as p1\n", 2, "before the first operation"),
        ("#!as p1\n#!as p2\n", 2, "only be written once"),
        ("#!format html\n", 1, "there is no format `html`"),
        ("#!quiet please\n", 1, "takes no arguments"),
        ("#!as\n", 1, "the form is `#!as role`"),
    ];
    for (script, line, message) in cases {
        let e = header(script).unwrap_err();
        assert_eq!(e.line, line, "{script}");
        assert!(e.message.contains(message), "{script}: {}", e.message);
    }
}

#[test]
fn 役割を読めないか役割のない登録の_as_は_run_のエラー() {
    omochabox::Lang::En.set();
    let e = ENTRY.run("\n#!as p9\ndraw p1 3\n").unwrap_err();
    assert_eq!(e.line, 2);
    assert!(e.message.contains("p9"), "{}", e.message);
    let plain = Entry::new::<Text>("plain");
    let e = plain.run("#!as p1\n").unwrap_err();
    assert!(
        e.message.contains("has no roles to choose from"),
        "{}",
        e.message
    );
}
