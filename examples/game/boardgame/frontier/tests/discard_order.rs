//! 捨て札の順序の非依存(R-033)。

mod common;

use common::{finish_setup, must};
use game_boardgame_frontier::frontier::rules::Command;
use game_boardgame_frontier::frontier::{
    waiting_for, Bundle, Config, Event, Game, Layout, Phase, Resume, Seat,
};

fn seven_with_three_discarders() -> Game {
    let mut g = finish_setup(Game::new(Config {
        players: 4,
        seed: 5,
        layout: Layout::Fixed,
        target: 10,
        max_turns: 0,
    }));
    // p1・p2・p4 を 8 枚以上にする(p3 は 7 枚で捨てない)
    let grants = [
        (Seat::P1, "salt=4,copper=5"),
        (Seat::P2, "spice=4,cloth=4,water=2"),
        (Seat::P3, "water=3"),
        (Seat::P4, "salt=3,spice=3,cloth=3,water=2"),
    ];
    for (seat, cards) in grants {
        let cards: Bundle = cards.parse().unwrap();
        g = must(g, Command::Grant { seat, cards }).0;
    }
    g = must(g, Command::Rig { a: 3, b: 4 }).0;
    let (g, events) = must(g, Command::Roll { seat: Seat::P1 });
    let required: Vec<Seat> = events
        .iter()
        .filter_map(|e| match e {
            Event::DiscardRequired { seat, .. } => Some(*seat),
            _ => None,
        })
        .collect();
    assert_eq!(required, vec![Seat::P1, Seat::P2, Seat::P4]);
    assert_eq!(waiting_for(&g), vec![Seat::P1, Seat::P2, Seat::P4]);
    g
}

/// 席ごとに捨てる組(手札から owed 枚)。
fn discard_for(g: &Game, seat: Seat) -> Command {
    let Phase::Discard { owed, .. } = &g.phase else {
        panic!("Discard でない");
    };
    let mut left = owed[seat.index()];
    let mut cards = Bundle::EMPTY;
    for r in g.seat(seat).hand.cards() {
        if left == 0 {
            break;
        }
        cards.add(r, 1);
        left -= 1;
    }
    Command::Discard { seat, cards }
}

fn permutations(items: &[Seat]) -> Vec<Vec<Seat>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut out = Vec::new();
    for i in 0..items.len() {
        let mut rest = items.to_vec();
        let first = rest.remove(i);
        for mut p in permutations(&rest) {
            p.insert(0, first);
            out.push(p);
        }
    }
    out
}

#[test]
fn 捨て札を全順列で入れても最後の状態が一致する() {
    let start = seven_with_three_discarders();
    let commands: Vec<(Seat, Command)> = [Seat::P1, Seat::P2, Seat::P4]
        .iter()
        .map(|s| (*s, discard_for(&start, *s)))
        .collect();
    let orders = permutations(&[Seat::P1, Seat::P2, Seat::P4]);
    assert_eq!(orders.len(), 6);
    let mut finals = Vec::new();
    for order in orders {
        let mut g = start.clone();
        for (i, seat) in order.iter().enumerate() {
            let c = commands.iter().find(|(s, _)| s == seat).unwrap().1.clone();
            g = must(g, c).0;
            if i < 2 {
                assert!(matches!(g.phase, Phase::Discard { .. }));
            }
        }
        assert_eq!(
            g.phase,
            Phase::Storm {
                resume: Resume::Main
            }
        );
        finals.push(g);
    }
    for g in &finals[1..] {
        assert_eq!(g, &finals[0]);
    }
}

#[test]
fn 捨て札の誤りは無視され_待つ席は変わらない() {
    let g = seven_with_three_discarders();
    let cases = [
        (Seat::P3, "water=1", "NotWaiting"),
        (Seat::P1, "salt=1", "WrongCount"),
        (Seat::P1, "spice=4", "NotEnough"),
    ];
    for (seat, cards, want) in cases {
        let (after, events) = common::apply(
            g.clone(),
            Command::Discard {
                seat,
                cards: cards.parse().unwrap(),
            },
        );
        assert_eq!(after, g);
        assert_eq!(
            format!("{events:?}"),
            format!("[Ignored {{ seat: Some({seat}), reason: {want} }}]")
        );
    }
    // 1 度捨てた席は、もう待っていない
    let c = discard_for(&g, Seat::P2);
    let g = must(g, c.clone()).0;
    assert_eq!(waiting_for(&g), vec![Seat::P1, Seat::P4]);
    let (_, events) = common::apply(g, c);
    assert!(format!("{events:?}").contains("NotWaiting"));
}
