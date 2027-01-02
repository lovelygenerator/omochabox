//! 役割ごとの観測(`omochabox::Observe`): 役割ごとの遊び手(`testing::Seats`)と、
//! 見え方だけを送る通信(`net::Host` / `net::Client`)。

use omochabox::wire::{Reader, Wire, WireError, Writer};
use omochabox::{Observe, Scope, Status, Visibility};
use omochabox_bot::{Bot, Sight};
use omochabox_runtime::net::{Client, Host, HostError, Update};
use omochabox_runtime::testing::{seen_by, Fuzz, Rng, Seats};
use omochabox_runtime::Runtime;

/// 2人が交互に、伏せた数(1〜9)を1つずつ足す。合計が 20 を超えたら決着。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Game {
    /// 席ごとに足した数(相手には見えない)
    hidden: [Vec<u8>; 2],
    /// 次の手番(0 か 1)
    turn: usize,
}

impl Game {
    fn total(&self) -> u32 {
        self.hidden.iter().flatten().map(|&n| u32::from(n)).sum()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(prefix = "p", offset = 1, max = 2)]
pub struct Seat(pub u8);

#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Role {
    Spectator,
    Seat(Seat),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// 足した(数は足した席と審判だけ)
    Added { seat: Seat, number: Option<u8> },
    /// 手番でない席が出した
    NotYourTurn { seat: Seat },
}

pub type Outcome = omochabox::Outcome<Game, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn add(state: Game, seat: Seat, number: u8) -> Outcome {
        let i = usize::from(seat.0);
        if i != state.turn || state.total() > 20 {
            return Outcome::only_event(state, Event::NotYourTurn { seat });
        }
        let mut hidden = state.hidden.clone();
        hidden[i].push(number);
        Outcome::only_event(
            Game {
                hidden,
                turn: 1 - state.turn,
            },
            Event::Added {
                seat,
                number: Some(number),
            },
        )
    }

    #[rule(status)]
    pub fn status(state: &Game) -> Status {
        if state.total() > 20 {
            Status::finished("over")
        } else {
            Status::awaiting_from([Seat(state.turn as u8).to_string()])
        }
    }
}

use rules::{Command, Rules};

/// ある役割から見た状態: 自分の数と、相手が足した回数だけ。
#[derive(Clone, PartialEq, Debug)]
pub struct View {
    mine: Vec<u8>,
    others: usize,
    turn: usize,
}

impl Wire for View {
    fn encode(&self, w: &mut Writer) {
        self.mine.encode(w);
        self.others.encode(w);
        self.turn.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(View {
            mine: Vec::decode(r)?,
            others: usize::decode(r)?,
            turn: usize::decode(r)?,
        })
    }
}

impl Wire for Event {
    fn encode(&self, w: &mut Writer) {
        match self {
            Event::Added { seat, number } => {
                0u8.encode(w);
                seat.0.encode(w);
                number.encode(w);
            }
            Event::NotYourTurn { seat } => {
                1u8.encode(w);
                seat.0.encode(w);
            }
        }
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(match u8::decode(r)? {
            0 => Event::Added {
                seat: Seat(u8::decode(r)?),
                number: Option::decode(r)?,
            },
            _ => Event::NotYourTurn {
                seat: Seat(u8::decode(r)?),
            },
        })
    }
}

impl Visibility for Rules {
    type Role = Role;
    fn roles(_: &Game) -> Vec<Role> {
        vec![Role::Spectator, Role::Seat(Seat(0)), Role::Seat(Seat(1))]
    }
    fn event_scope(event: &Event) -> Scope<Role, Event> {
        match event {
            Event::Added { seat, .. } => Scope::Redacted {
                full: vec![Role::Seat(*seat)],
                others: Event::Added {
                    seat: *seat,
                    number: None,
                },
            },
            Event::NotYourTurn { seat } => Scope::Only(vec![Role::Seat(*seat)]),
        }
    }
}

impl Observe for Rules {
    type View = View;
    fn view(state: &Game, role: Option<&Role>) -> View {
        let me = match role {
            Some(Role::Seat(s)) => Some(usize::from(s.0)),
            _ => None,
        };
        View {
            mine: me.map_or_else(Vec::new, |i| state.hidden[i].clone()),
            others: (0..2)
                .filter(|&i| Some(i) != me)
                .map(|i| state.hidden[i].len())
                .sum(),
            turn: state.turn,
        }
    }
    fn may_issue(command: &Command, role: &Role) -> bool {
        match command {
            Command::Add { seat, .. } => *role == Role::Seat(*seat),
        }
    }
}

fn p(i: u8) -> Role {
    Role::Seat(Seat(i))
}

#[test]
fn 席の遊び手には自分から見た状態と見えたイベントだけが渡る() {
    let mut seen_numbers = Vec::new();
    let me = |rng: &mut Rng, role: &Role, v: &View| {
        let Role::Seat(seat) = *role else { return None };
        (v.turn == usize::from(seat.0)).then(|| Command::Add {
            seat,
            number: rng.below(9) as u8 + 1,
        })
    };
    // p2 は見えたイベントを記録する(p1 の数は伏せてある)
    struct Watcher<'a>(&'a mut Vec<Option<u8>>);
    impl omochabox_runtime::testing::RolePolicy<Rules> for Watcher<'_> {
        fn choose(
            &mut self,
            rng: &mut Rng,
            role: &Role,
            v: &View,
            seen: &[Event],
        ) -> Option<Command> {
            for e in seen {
                if let Event::Added {
                    seat: Seat(0),
                    number,
                } = e
                {
                    self.0.push(*number);
                }
            }
            let Role::Seat(seat) = *role else { return None };
            (v.turn == usize::from(seat.0)).then(|| Command::Add {
                seat,
                number: rng.below(9) as u8 + 1,
            })
        }
    }
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=5)
        .steps(50)
        .determinism(false)
        .policy(
            Seats::new()
                .seat(p(0), me)
                .seat(p(1), Watcher(&mut seen_numbers)),
        )
        .stop_on_finished()
        .run();
    assert!(runs.iter().all(|r| r.result() == Some("over")));
    assert!(!seen_numbers.is_empty());
    assert!(
        seen_numbers.iter().all(Option::is_none),
        "相手の数は見えない"
    );
}

#[test]
#[should_panic(expected = "which that role may not issue")]
fn ほかの席のコマンドを選ぶ遊び手は失敗する() {
    omochabox::Lang::En.set();
    let cheat = |_: &mut Rng, _: &Role, _: &View| {
        Some(Command::Add {
            seat: Seat(1),
            number: 1,
        })
    };
    Fuzz::<Rules>::new()
        .seeds(1..=1)
        .steps(5)
        .policy(Seats::new().seat(p(0), cheat))
        .run();
}

/// 見えた出来事の数を足す対戦相手。`reset` で忘れる。
struct Counter(u8);

impl Bot<Rules> for Counter {
    fn choose(&mut self, rng: &mut omochabox::Rng, sight: &Sight<'_, Rules>) -> Option<Command> {
        let Role::Seat(seat) = *sight.role() else {
            return None;
        };
        self.0 += sight.seen().len() as u8;
        let number = self.0 + rng.below(3) as u8;
        Some(Command::Add { seat, number })
    }

    fn reset(&mut self) {
        self.0 = 0;
    }
}

#[test]
fn 対戦相手を席に座らせると_見えた出来事が渡り_シードごとに始めからになる() {
    // 決定論の確認(同じシードを2回流す)が、乱数と `reset` の受け渡しも確かめる
    let runs = Fuzz::<Rules>::new()
        .seeds(0..20)
        .steps(50)
        .policy(Seats::new().bot(p(0), Counter(0)).bot(p(1), Counter(0)))
        .stop_on_finished()
        .run();
    for run in &runs {
        assert_eq!(run.result(), Some("over"));
        let numbers = run.events.iter().filter_map(|e| match e {
            Event::Added { number, .. } => *number,
            Event::NotYourTurn { .. } => None,
        });
        // n 手目の席は、それまでの n 回を全部見ている
        for (n, number) in numbers.enumerate() {
            assert!((n as u8..n as u8 + 3).contains(&number), "{n}: {number}");
        }
    }
}

#[test]
fn 見えたイベントの列は伏せた値を伏せたまま返す() {
    let events = vec![
        Event::Added {
            seat: Seat(0),
            number: Some(7),
        },
        Event::NotYourTurn { seat: Seat(0) },
    ];
    assert_eq!(seen_by::<Rules>(&events, Some(&p(0))), events);
    assert_eq!(
        seen_by::<Rules>(&events, Some(&p(1))),
        vec![Event::Added {
            seat: Seat(0),
            number: None
        }]
    );
    assert_eq!(seen_by::<Rules>(&events, None), events);
}

#[test]
fn ホストは役割ごとの見え方だけを送り他の席のコマンドを拒む() {
    let mut host = Host::<Rules>::new(Game::default());
    let a = host.join(p(0));
    let b = host.join(p(1));
    let watcher = host.join(Role::Spectator);
    let mut ca = Client::<Rules>::new(p(0));
    let mut cb = Client::<Rules>::new(p(1));

    // 最初の1通は全員に届く
    let first = host.flush();
    assert_eq!(first.len(), 3);
    // 変わらなければ送らない
    assert!(host.flush().is_empty());

    let line = ca.command_line(&Command::Add {
        seat: Seat(0),
        number: 8,
    });
    host.receive(a, &line).unwrap();
    assert!(matches!(
        host.receive(b, &line),
        Err(HostError::NotAllowed { .. })
    ));
    assert!(matches!(host.receive(b, "fly"), Err(HostError::BadLine(_))));
    host.apply();

    for (id, update) in host.flush() {
        // 1行の文字列で運ぶ
        let line = update.to_line();
        let update = Update::<View, Event>::from_line(&line).unwrap();
        if id == a {
            ca.apply(update);
        } else if id == b {
            cb.apply(update);
        } else {
            assert_eq!(id, watcher);
            assert_eq!(update.view.others, 1);
        }
    }
    assert_eq!(ca.view().unwrap().mine, vec![8]);
    assert_eq!(
        ca.take_events(),
        vec![Event::Added {
            seat: Seat(0),
            number: Some(8)
        }]
    );
    assert_eq!(cb.view().unwrap().mine, Vec::<u8>::new());
    assert_eq!(cb.view().unwrap().others, 1);
    assert_eq!(
        cb.take_events(),
        vec![Event::Added {
            seat: Seat(0),
            number: None
        }]
    );
    assert_eq!(host.runtime().state().hidden[0], vec![8]);
}
