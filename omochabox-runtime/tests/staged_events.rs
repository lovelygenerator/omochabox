//! 仕込みのコマンドから出たイベントは審判だけのもの: 通信(`net::Host`)と役割ごとの遊び手(`testing::Seats`)。

use omochabox::{Observe, Scope, Visibility};
use omochabox_runtime::net::Host;
use omochabox_runtime::testing::{Fixed, Fuzz, Rng, RolePolicy, Seats};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Table {
    coins: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Role {
    Player,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Changed { coins: u32 },
}

pub type Outcome = omochabox::Outcome<Table, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn earn(state: Table) -> Outcome {
        let coins = state.coins + 1;
        Outcome::only_event(Table { coins }, Event::Changed { coins })
    }

    #[rule(command, staging)]
    pub fn set(state: Table, coins: u32) -> Outcome {
        let _ = state;
        Outcome::only_event(Table { coins }, Event::Changed { coins })
    }
}

use rules::{Command, Rules};

impl Visibility for Rules {
    type Role = Role;
    fn roles(_: &Table) -> Vec<Role> {
        vec![Role::Player]
    }
    fn event_scope(_: &Event) -> Scope<Role, Event> {
        Scope::All
    }
}

impl Observe for Rules {
    type View = u32;
    fn view(state: &Table, _: Option<&Role>) -> u32 {
        state.coins
    }
}

#[test]
fn 仕込みのコマンドから出たイベントは参加者に送らない() {
    let mut host = Host::<Rules>::new(Table::default());
    host.join(Role::Player);
    host.command(Command::Set { coins: 10 });
    host.command(Command::Earn);
    host.apply();
    let sent = host.flush();
    // 結果の見え方は届き、イベントは仕込みでないコマンドの分だけ
    assert_eq!(sent[0].1.view, 11);
    assert_eq!(sent[0].1.events, vec![Event::Changed { coins: 11 }]);
}

/// 見えたイベントを溜め、毎手1枚かせぐ遊び手。
struct Watcher<'a>(&'a mut Vec<Event>);

impl RolePolicy<Rules> for Watcher<'_> {
    fn choose(&mut self, _: &mut Rng, _: &Role, _: &u32, seen: &[Event]) -> Option<Command> {
        self.0.extend_from_slice(seen);
        Some(Command::Earn)
    }
}

#[test]
fn 仕込みのコマンドから出たイベントは役割ごとの遊び手に渡さない() {
    let mut seen = Vec::new();
    Fuzz::<Rules>::new()
        .seeds(1..=1)
        .steps(3)
        .determinism(false)
        .policy(
            Fixed::new([Command::Set { coins: 10 }])
                .then(Seats::new().seat(Role::Player, Watcher(&mut seen))),
        )
        .run();
    assert_eq!(seen, vec![Event::Changed { coins: 11 }]);
}
