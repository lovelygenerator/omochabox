//! 役割で配信先を絞る(`Visibility` / `Scope` / `NarrateAs` / CLI の `--as`)。

use std::fmt;
use std::str::FromStr;

use omochabox::{Outcome, Scope, Status, Visibility};
use omochabox_runtime::cli::Entry;
use omochabox_runtime::report::{EventOf, StateOf};
use omochabox_runtime::{Format, Narrate, NarrateAs};

#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Seat {
    P1,
    P2,
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    /// 席ごとの手札(引いたカードの値)
    hands: [Vec<u32>; 2],
    /// 次に引くカード(仕込みで決める)
    next: u32,
    /// 公開の得点
    score: u32,
}

#[derive(Clone, Debug)]
pub enum Event {
    /// 引いた。カードは本人と審判だけ(ほかの人には `None`)
    Drew { seat: Seat, card: Option<u32> },
    /// 得点(全員)
    Scored { points: u32 },
    /// 山を仕込んだ(審判だけ)
    Rigged { card: u32 },
    /// 無効な操作(出した本人と審判だけ)
    Ignored { seat: Seat },
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn draw(state: Table, seat: Seat) -> Outcome<Table, Event> {
        let mut state = state;
        let card = state.next;
        state.hands[seat as usize].push(card);
        state.next += 1;
        Outcome::only_event(
            state,
            Event::Drew {
                seat,
                card: Some(card),
            },
        )
    }

    #[rule(command)]
    pub fn score(state: Table, seat: Seat, points: u32) -> Outcome<Table, Event> {
        if state.hands[seat as usize].is_empty() {
            return Outcome::only_event(state, Event::Ignored { seat });
        }
        let mut state = state;
        state.score += points;
        Outcome::only_event(state, Event::Scored { points })
    }

    /// 席に札を配る仕込み(引いたのと同じ `Drew` を出す)
    #[rule(command, staging)]
    pub fn give(state: Table, seat: Seat, card: u32) -> Outcome<Table, Event> {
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

    #[rule(command, staging)]
    pub fn rig(state: Table, card: u32) -> Outcome<Table, Event> {
        let mut state = state;
        state.next = card;
        Outcome::only_event(state, Event::Rigged { card })
    }

    #[rule(status)]
    pub fn status(state: &Table) -> Status {
        if state.score >= 10 {
            Status::finished("done").attr("score", state.score)
        } else {
            Status::awaiting_from(["p1", "p2"])
        }
    }
}

/// 役割: 観戦者と各席
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Spectator,
    Seat(Seat),
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Role::Spectator => f.write_str("spectator"),
            Role::Seat(s) => write!(f, "{s}"),
        }
    }
}

impl FromStr for Role {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "spectator" => Ok(Role::Spectator),
            _ => s
                .parse::<Seat>()
                .map(Role::Seat)
                .map_err(|_| format!("spectator / p1 / p2 のどれか(「{s}」)")),
        }
    }
}

impl Visibility for rules::Rules {
    type Role = Role;

    fn roles(_: &Table) -> Vec<Role> {
        vec![Role::Spectator, Role::Seat(Seat::P1), Role::Seat(Seat::P2)]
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
            Event::Ignored { seat } => Scope::Only(vec![Role::Seat(*seat)]),
            Event::Rigged { .. } => Scope::Only(Vec::new()),
            Event::Scored { .. } => Scope::All,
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
            Event::Scored { points } => format!("{points} 点"),
            Event::Rigged { card } => format!("山を {card} にした"),
            Event::Ignored { seat } => format!("{seat} の操作は無効"),
        }
    }

    fn state(state: &StateOf<Self>) -> Vec<String> {
        vec![format!("p1 {:?} / p2 {:?}", state.hands[0], state.hands[1])]
    }
}

impl NarrateAs for Text {
    fn state_as(state: &StateOf<Self>, role: &Role) -> Vec<String> {
        let shown = |seat: Seat| match role {
            Role::Seat(me) if *me == seat => format!("{seat} {:?}", state.hands[seat as usize]),
            _ => format!("{seat} {}枚", state.hands[seat as usize].len()),
        };
        vec![format!("{} / {}", shown(Seat::P1), shown(Seat::P2))]
    }
}

const ENTRY: Entry = Entry::with_roles::<Text>("cards");
const SCRIPT: &str = "rig 7\ndraw p1\ndraw p2\nscore p1 5\nshow\n";

fn render(role: Option<&str>, format: Format) -> String {
    match role {
        None => ENTRY.render(SCRIPT, format).unwrap(),
        Some(r) => ENTRY.render_as(SCRIPT, format, r).unwrap().unwrap(),
    }
}

#[test]
fn 審判には全部見える() {
    let log = render(None, Format::Text);
    assert!(log.contains("rig 7"));
    assert!(log.contains("山を 7 にした"));
    assert!(log.contains("p1 が 7 を引いた") && log.contains("p2 が 8 を引いた"));
    assert!(log.contains("p1 [7] / p2 [8]"));
}

#[test]
fn 観戦者には仕込みの行も引いた札も見えない() {
    for format in [Format::Text, Format::JsonLines] {
        let log = render(Some("spectator"), format);
        assert!(!log.contains("rig"), "{log}");
        assert!(!log.contains("Rigged") && !log.contains("山を"), "{log}");
        assert!(!log.contains("card: Some"), "{log}");
    }
    let text = render(Some("spectator"), Format::Text);
    assert!(text.contains("p1 が1枚引いた") && text.contains("p2 が1枚引いた"));
    assert!(text.contains("p1 1枚 / p2 1枚"));
    assert!(text.contains("5 点"));
}

#[test]
fn 席には自分の札だけが見える() {
    let log = render(Some("p2"), Format::Text);
    assert!(log.contains("p1 が1枚引いた"));
    assert!(log.contains("p2 が 8 を引いた"));
    assert!(log.contains("p1 1枚 / p2 [8]"));
    let jsonl = render(Some("p2"), Format::JsonLines);
    assert!(jsonl.contains("card: None") && jsonl.contains("card: Some(8)"));
}

#[test]
fn 無効な操作は出した本人と審判だけに見える() {
    let script = "score p2 3\n";
    let p2 = ENTRY
        .render_as(script, Format::Text, "p2")
        .unwrap()
        .unwrap();
    let p1 = ENTRY
        .render_as(script, Format::Text, "p1")
        .unwrap()
        .unwrap();
    let referee = ENTRY.render(script, Format::Text).unwrap();
    assert!(p2.contains("p2 の操作は無効"));
    assert!(referee.contains("p2 の操作は無効"));
    assert!(!p1.contains("無効"), "{p1}");
    assert!(p1.contains("score p2 3"), "操作の行は公開のまま: {p1}");
}

#[test]
fn 読めない役割と役割のない登録は理由を返す() {
    let err = ENTRY.render_as(SCRIPT, Format::Text, "p9").unwrap_err();
    assert!(err.contains("p9"), "{err}");
    let plain = Entry::new::<Text>("plain");
    assert!(!plain.has_roles());
    assert!(plain.render_as(SCRIPT, Format::Text, "p1").is_err());
}

#[test]
fn 仕込みのコマンドの見え方は既定で審判だけ() {
    use omochabox::Seen;
    let rig = rules::Command::Rig { card: 1 };
    let draw = rules::Command::Draw { seat: Seat::P1 };
    let spectator = Role::Spectator;
    assert_eq!(
        <rules::Rules as Visibility>::command_scope(&rig).seen_by(Some(&spectator)),
        Seen::Hidden
    );
    assert_eq!(
        <rules::Rules as Visibility>::command_scope(&rig).seen_by(None),
        Seen::Same
    );
    assert_eq!(
        <rules::Rules as Visibility>::command_scope(&draw).seen_by(Some(&spectator)),
        Seen::Same
    );
}

#[test]
fn 仕込みのコマンドから出たイベントは審判だけに見える() {
    // `Drew` は本来、引いた本人に見える。仕込み(`give`)から出たときは、本人にも見せない
    let script = "give p1 4\nshow\n";
    let p1 = ENTRY
        .render_as(script, Format::Text, "p1")
        .unwrap()
        .unwrap();
    let referee = ENTRY.render(script, Format::Text).unwrap();
    assert!(!p1.contains("give") && !p1.contains("引いた"), "{p1}");
    assert!(p1.contains("p1 [4]"), "状態は見える: {p1}");
    assert!(referee.contains("give p1 4") && referee.contains("p1 が 4 を引いた"));
    let jsonl = ENTRY
        .render_as(script, Format::JsonLines, "p1")
        .unwrap()
        .unwrap();
    assert!(!jsonl.contains("Drew"), "{jsonl}");
}

#[test]
fn 説明の_json_に初期状態での役割の名前が出る() {
    let json = ENTRY.describe_json();
    assert!(
        json.contains(r#""roles":["spectator","p1","p2"]"#),
        "{json}"
    );
    assert!(Entry::new::<Text>("plain")
        .describe_json()
        .contains(r#""roles":null"#));
}
