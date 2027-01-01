//! 無効なコマンドの理由(4 章の表)を、1 つずつ決まった局面で出す。表の上から順に判定することも確かめる。

mod common;

use common::{apply, finish_setup, must};
use game_boardgame_frontier::frontier::rules::Command;
use game_boardgame_frontier::frontier::{
    cost, geometry, Bundle, Config, EdgeId, Event, Game, HexId, Ignore, Layout, Phase, PlanKind,
    Resource, Seat, VertexId, Victim, EDGES,
};
use omochabox::Arg;

fn config(players: u8) -> Config {
    Config {
        players,
        seed: 3,
        layout: Layout::Fixed,
        target: 10,
        max_turns: 0,
    }
}

/// 4 人の初期配置を終え、p1 の Main にした卓(手札は空、銀行は各 20 から配った分を戻す)。
fn main_p1() -> Game {
    let mut g = finish_setup(Game::new(config(4)));
    for s in &mut g.seats {
        s.hand = Bundle::EMPTY;
    }
    g.bank = Bundle::each(20);
    g.phase = Phase::Main;
    g
}

fn give(g: &mut Game, seat: Seat, cards: &str) {
    let cards: Bundle = cards.parse().unwrap();
    g.bank = g.bank.minus(&cards);
    g.seats[seat.index()].hand = g.seats[seat.index()].hand.plus(&cards);
}

/// p1 の街道に接する、空いていてつながる辺。
fn connected_edge(g: &Game) -> EdgeId {
    let geo = geometry();
    (0..EDGES)
        .find(|&e| {
            g.edges[e].is_none() && {
                let (a, b) = geo.ends[e];
                [a, b].iter().any(|&x| {
                    geo.vertex_edges[x]
                        .iter()
                        .any(|&f| g.edges[f] == Some(Seat::P1))
                        && !matches!(g.vertices[x], Some(b) if b.owner != Seat::P1)
                })
            }
        })
        .map(EdgeId::from_index)
        .unwrap()
}

/// p1 の野営地の頂点。
fn own_camp(g: &Game) -> VertexId {
    let i = g
        .vertices
        .iter()
        .position(|b| b.is_some_and(|b| b.owner == Seat::P1))
        .unwrap();
    VertexId::from_index(i)
}

fn reason_of(g: Game, c: Command) -> Ignore {
    let before = g.clone();
    let text = format!("{c:?}");
    let (after, events) = apply(g, c);
    assert_eq!(after, before, "{text}: 無視したのに状態が変わった");
    match events.as_slice() {
        [Event::Ignored { reason, .. }] => *reason,
        other => panic!("{text}: 無視されなかった {other:?}"),
    }
}

#[test]
fn 無視の理由が全部出る() {
    let mut seen: Vec<Ignore> = Vec::new();
    let mut expect = |g: Game, c: Command, want: Ignore| {
        let got = reason_of(g, c.clone());
        assert_eq!(got, want, "{c:?}");
        seen.push(got);
    };
    let p1 = Seat::P1;
    let p2 = Seat::P2;

    // GameOver: 決着の後は仕込みも含めて全部
    let mut g = main_p1();
    g.phase = Phase::Over {
        result: "timeout".into(),
    };
    expect(g.clone(), Command::Pass { seat: p1 }, Ignore::GameOver);
    expect(g.clone(), Command::Rig { a: 1, b: 1 }, Ignore::GameOver);
    expect(
        g,
        Command::Stack {
            kind: PlanKind::Guard,
        },
        Ignore::GameOver,
    );

    // NoSuchSeat: 人数の外の席(deal の相手も)
    let g3 = finish_setup(Game::new(config(3)));
    expect(
        g3.clone(),
        Command::Roll { seat: Seat::P4 },
        Ignore::NoSuchSeat,
    );
    expect(
        g3,
        Command::Grant {
            seat: Seat::P4,
            cards: Bundle::EMPTY,
        },
        Ignore::NoSuchSeat,
    );

    // AlreadyStarted / BadSetup
    let setup = |players, target, max_turns| Command::Setup {
        seat: p2,
        players,
        seed: 0,
        layout: Layout::Random,
        target,
        max_turns,
    };
    expect(main_p1(), setup(4, 10, 0), Ignore::AlreadyStarted);
    let mut placed = Game::default();
    placed = must(
        placed,
        Command::Camp {
            seat: p1,
            at: VertexId(1),
        },
    )
    .0;
    expect(placed, setup(4, 10, 0), Ignore::AlreadyStarted);
    expect(Game::default(), setup(5, 10, 0), Ignore::BadSetup);
    expect(Game::default(), setup(1, 10, 0), Ignore::BadSetup);
    expect(Game::default(), setup(2, 2, 0), Ignore::BadSetup);
    expect(Game::default(), setup(2, 21, 0), Ignore::BadSetup);
    expect(Game::default(), setup(2, 10, 10_001), Ignore::BadSetup);

    // WrongPhase / NotYourTurn
    let mut before_roll = main_p1();
    before_roll.phase = Phase::BeforeRoll;
    expect(
        before_roll.clone(),
        Command::Pass { seat: p1 },
        Ignore::WrongPhase,
    );
    expect(
        before_roll.clone(),
        Command::Roll { seat: p2 },
        Ignore::NotYourTurn,
    );
    expect(
        Game::default(),
        Command::Trail {
            seat: p1,
            at: EdgeId(1),
        },
        Ignore::WrongPhase,
    );
    expect(
        Game::default(),
        Command::Camp {
            seat: p2,
            at: VertexId(1),
        },
        Ignore::NotYourTurn,
    );

    // 交易: NotYourTurn(手番の席の accept・他の席の deal)/ NotWaiting / NotAccepted / NotEnough
    let mut g = main_p1();
    give(&mut g, p1, "salt=1");
    give(&mut g, Seat::P3, "spice=1");
    let offer = Command::Offer {
        seat: p1,
        give: "salt=1".parse().unwrap(),
        get: "spice=1".parse().unwrap(),
    };
    let trade = must(g, offer).0;
    expect(
        trade.clone(),
        Command::Accept { seat: p1 },
        Ignore::NotYourTurn,
    );
    expect(
        trade.clone(),
        Command::Withdraw { seat: p2 },
        Ignore::NotYourTurn,
    );
    expect(
        trade.clone(),
        Command::Accept { seat: p2 },
        Ignore::NotEnough,
    );
    expect(
        trade.clone(),
        Command::Deal {
            seat: p1,
            partner: Seat::P3,
        },
        Ignore::NotAccepted,
    );
    expect(
        trade.clone(),
        Command::Deal {
            seat: p1,
            partner: p1,
        },
        Ignore::NotAccepted,
    );
    let answered = must(trade, Command::Reject { seat: p2 }).0;
    expect(answered, Command::Reject { seat: p2 }, Ignore::NotWaiting);

    // 置く場所: NoSuchPlace / Occupied / TooClose / NotConnected / NotYourCamp / NoPieces / NotEnough
    let g = main_p1();
    let mine = own_camp(&g);
    let near = VertexId::from_index(geometry().neighbors[mine.index().unwrap()][0]);
    let own_trail = EdgeId::from_index(g.edges.iter().position(|e| *e == Some(p1)).unwrap());
    expect(
        g.clone(),
        Command::Camp {
            seat: p1,
            at: VertexId(99),
        },
        Ignore::NoSuchPlace,
    );
    expect(
        g.clone(),
        Command::Trail {
            seat: p1,
            at: EdgeId(0),
        },
        Ignore::NoSuchPlace,
    );
    expect(
        g.clone(),
        Command::Town {
            seat: p1,
            at: VertexId(55),
        },
        Ignore::NoSuchPlace,
    );
    expect(
        g.clone(),
        Command::Camp { seat: p1, at: mine },
        Ignore::Occupied,
    );
    expect(
        g.clone(),
        Command::Trail {
            seat: p1,
            at: own_trail,
        },
        Ignore::Occupied,
    );
    expect(
        g.clone(),
        Command::Camp { seat: p1, at: near },
        Ignore::TooClose,
    );
    let far = (1..=54)
        .map(VertexId)
        .find(|v| {
            let i = v.index().unwrap();
            game_boardgame_frontier::frontier::check::distance_ok(&g.vertices, i)
                && !geometry().vertex_edges[i]
                    .iter()
                    .any(|&e| g.edges[e].is_some())
        })
        .unwrap();
    expect(
        g.clone(),
        Command::Camp { seat: p1, at: far },
        Ignore::NotConnected,
    );
    let far_edge = geometry().vertex_edges[far.index().unwrap()][0];
    expect(
        g.clone(),
        Command::Trail {
            seat: p1,
            at: EdgeId::from_index(far_edge),
        },
        Ignore::NotConnected,
    );
    expect(
        g.clone(),
        Command::Town { seat: p1, at: far },
        Ignore::NotYourCamp,
    );
    expect(
        g.clone(),
        Command::Trail {
            seat: p1,
            at: connected_edge(&g),
        },
        Ignore::NotEnough,
    );
    expect(
        g.clone(),
        Command::Town { seat: p1, at: mine },
        Ignore::NotEnough,
    );
    let mut full = g.clone();
    let target = connected_edge(&full);
    let mut placed = full.edges.iter().filter(|e| **e == Some(p1)).count();
    for (e, edge) in full.edges.iter_mut().enumerate() {
        if placed == 14 {
            break;
        }
        if edge.is_none() && EdgeId::from_index(e) != target {
            *edge = Some(p1);
            placed += 1;
        }
    }
    expect(
        full,
        Command::Trail {
            seat: p1,
            at: target,
        },
        Ignore::NoPieces,
    );

    // 買う: NotEnough → DeckEmpty
    expect(g.clone(), Command::Buy { seat: p1 }, Ignore::NotEnough);
    let mut empty = g.clone();
    give(&mut empty, p1, &cost::PLAN.to_string());
    empty.deck.clear();
    expect(empty, Command::Buy { seat: p1 }, Ignore::DeckEmpty);

    // 計画カード: NoCard(今の手番に買った札だけ)/ AlreadyPlayed / WrongCount / BankEmpty
    let mut fresh = g.clone();
    fresh.seats[0].fresh = vec![PlanKind::Guard];
    expect(fresh, Command::Guard { seat: p1 }, Ignore::NoCard);
    let mut cards = g.clone();
    cards.seats[0].ready = vec![PlanKind::Guard, PlanKind::Plenty, PlanKind::Hoard];
    cards
        .deck
        .retain(|k| *k == PlanKind::Paving || *k == PlanKind::Monument);
    let played = must(
        cards.clone(),
        Command::Hoard {
            seat: p1,
            resource: Resource::Salt,
        },
    )
    .0;
    expect(played, Command::Guard { seat: p1 }, Ignore::AlreadyPlayed);
    expect(
        cards.clone(),
        Command::Plenty {
            seat: p1,
            cards: "salt=3".parse().unwrap(),
        },
        Ignore::WrongCount,
    );
    let mut dry = cards.clone();
    dry.bank.take(Resource::Salt, 20);
    dry.seats[1].hand.add(Resource::Salt, 20);
    expect(
        dry.clone(),
        Command::Plenty {
            seat: p1,
            cards: "salt=1,spice=1".parse().unwrap(),
        },
        Ignore::BankEmpty,
    );
    expect(
        g.clone(),
        Command::Plenty {
            seat: p1,
            cards: "salt=2".parse().unwrap(),
        },
        Ignore::NoCard,
    );

    // 市場の交易: NotEnough → BankEmpty → BadTrade
    let mut sea = g.clone();
    give(&mut sea, p1, "copper=4");
    expect(
        g.clone(),
        Command::Bank {
            seat: p1,
            give: Resource::Copper,
            get: Resource::Salt,
        },
        Ignore::NotEnough,
    );
    expect(
        sea.clone(),
        Command::Bank {
            seat: p1,
            give: Resource::Copper,
            get: Resource::Copper,
        },
        Ignore::BadTrade,
    );
    let mut sea_dry = sea.clone();
    sea_dry.bank.take(Resource::Salt, 20);
    sea_dry.seats[1].hand.add(Resource::Salt, 20);
    expect(
        sea_dry,
        Command::Bank {
            seat: p1,
            give: Resource::Copper,
            get: Resource::Salt,
        },
        Ignore::BankEmpty,
    );

    // 申し出: BadTrade / TooManyOffers
    let mut o = g.clone();
    give(&mut o, p1, "salt=2");
    let offer = |give: &str, get: &str| Command::Offer {
        seat: p1,
        give: give.parse().unwrap(),
        get: get.parse().unwrap(),
    };
    expect(o.clone(), offer("-", "spice=1"), Ignore::BadTrade);
    expect(o.clone(), offer("salt=1", "-"), Ignore::BadTrade);
    expect(
        o.clone(),
        offer("salt=1", "salt=1,spice=1"),
        Ignore::BadTrade,
    );
    expect(o.clone(), offer("salt=3", "spice=1"), Ignore::NotEnough);
    o.offers = 3;
    expect(o, offer("salt=1", "spice=1"), Ignore::TooManyOffers);

    // 砂嵐: SameHex / BadVictim
    let mut r = g.clone();
    r.phase = Phase::Storm {
        resume: game_boardgame_frontier::frontier::Resume::Main,
    };
    let storm = r.storm;
    expect(
        r.clone(),
        Command::Raid {
            seat: p1,
            at: storm,
            victim: Victim::Nobody,
        },
        Ignore::SameHex,
    );
    expect(
        r.clone(),
        Command::Raid {
            seat: p1,
            at: HexId(20),
            victim: Victim::Nobody,
        },
        Ignore::NoSuchPlace,
    );
    // 誰の建物もないタイルで席を選ぶ / 手札のない相手 / 自分
    let empty_hex = (0..19)
        .find(|&h| {
            HexId::from_index(h) != storm
                && geometry().corners[h]
                    .iter()
                    .all(|&v| r.vertices[v].is_none())
        })
        .map(HexId::from_index)
        .unwrap();
    expect(
        r.clone(),
        Command::Raid {
            seat: p1,
            at: empty_hex,
            victim: Victim::Seat(p2),
        },
        Ignore::BadVictim,
    );
    let p2_hex = (0..19)
        .find(|&h| {
            HexId::from_index(h) != storm
                && geometry().corners[h]
                    .iter()
                    .any(|&v| r.vertices[v].is_some_and(|b| b.owner == p2))
        })
        .map(HexId::from_index)
        .unwrap();
    expect(
        r.clone(),
        Command::Raid {
            seat: p1,
            at: p2_hex,
            victim: Victim::Seat(p2),
        },
        Ignore::BadVictim,
    );
    expect(
        r.clone(),
        Command::Raid {
            seat: p1,
            at: p2_hex,
            victim: Victim::Seat(p1),
        },
        Ignore::BadVictim,
    );
    let mut rich = r.clone();
    give(&mut rich, p2, "cloth=1");
    expect(
        rich.clone(),
        Command::Raid {
            seat: p1,
            at: p2_hex,
            victim: Victim::Nobody,
        },
        Ignore::BadVictim,
    );
    must(
        rich,
        Command::Raid {
            seat: p1,
            at: p2_hex,
            victim: Victim::Seat(p2),
        },
    );

    // 捨て札: WrongCount(枚数違い)は discard_order.rs、ここでは表の順(NotEnough が先)
    // 仕込み: BadDice / NoCard / BankEmpty
    expect(g.clone(), Command::Rig { a: 0, b: 3 }, Ignore::BadDice);
    expect(g.clone(), Command::Rig { a: 3, b: 7 }, Ignore::BadDice);
    let mut no_guard = g.clone();
    no_guard.deck.retain(|k| *k != PlanKind::Guard);
    expect(
        no_guard,
        Command::Stack {
            kind: PlanKind::Guard,
        },
        Ignore::NoCard,
    );
    expect(
        dry,
        Command::Grant {
            seat: p1,
            cards: "salt=1".parse().unwrap(),
        },
        Ignore::BankEmpty,
    );

    seen.sort_by_key(|r| Ignore::ALL.iter().position(|x| x == r));
    seen.dedup();
    assert_eq!(seen, Ignore::ALL.to_vec(), "出なかった理由がある");
    let _ = PlanKind::ALL;
}
