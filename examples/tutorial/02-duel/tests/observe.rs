//! 役割ごとの観測: 遊び手は自分の見え方だけで選び(`Seats`)、通信のホストは見え方だけを送る(`net::Host`)。

mod common;

use common::Strategy;
use omochabox_runtime::net::{Client, Host};
use omochabox_runtime::testing::{Fixed, Fuzz, Rng, Seats, Tally, UNFINISHED};
use omochabox_runtime::Runtime;
use tutorial_duel::duel::rules::{Command, Rules};
use tutorial_duel::duel::{Duel, Phase, Played, Role, Seat, View};

/// 札を待っている間だけ、作戦で選ぶ(自分の見え方だけを見る)。
fn seat_policy(strategy: Strategy) -> impl FnMut(&mut Rng, &Role, &View) -> Option<Command> {
    move |rng, role, v| {
        let Role::Seat(seat) = *role else { return None };
        let mine = v.seats[seat.index()];
        (v.phase == Phase::Bidding && mine.played == Played::No).then(|| Command::Play {
            seat,
            card: strategy.choose(rng, v, seat),
        })
    }
}

#[test]
fn 席ごとの遊び手で最後まで遊べる() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=200)
        .steps(200)
        .policy(
            Fixed::new([Command::Start { seed: 7 }]).then(
                Seats::new()
                    .seat(Role::Seat(Seat::P1), seat_policy(Strategy::Greedy))
                    .seat(Role::Seat(Seat::P2), seat_policy(Strategy::Random)),
            ),
        )
        .uncovered(["start"])
        .stop_on_finished()
        .run();
    let tally = Tally::of(&runs);
    assert_eq!(tally.get(UNFINISHED), 0, "{tally:?}");
    assert_eq!(tally.total(), 200);
}

#[test]
fn ホストは相手の伏せた札を送らない() {
    let mut host = Host::<Rules>::new(Duel::default());
    let p1 = host.join(Role::Seat(Seat::P1));
    let p2 = host.join(Role::Seat(Seat::P2));
    let mut c2 = Client::<Rules>::new(Role::Seat(Seat::P2));
    host.command(Command::Start { seed: 3 });
    host.apply();
    host.flush();

    // p1 が札を出す(p2 を名乗って出すことはできない)
    let v1 = tutorial_duel::duel::view(host.runtime().state(), Some(Role::Seat(Seat::P1)));
    let card = v1.seats[0].unrevealed.cards().next().unwrap();
    let line = format!("play p1 {card}");
    assert!(host.receive(p2, &line).is_err());
    host.receive(p1, &line).unwrap();
    host.apply();
    for (id, update) in host.flush() {
        if id == p2 {
            c2.apply(update);
        }
    }
    let seen = c2.view().unwrap();
    assert_eq!(
        seen.seats[0].played,
        Played::Hidden,
        "出したことだけが見える"
    );
    let events = c2.take_events();
    assert!(
        events.iter().all(|e| !format!("{e:?}").contains("Some(")),
        "伏せた札もシードも届かない: {events:?}"
    );
}
