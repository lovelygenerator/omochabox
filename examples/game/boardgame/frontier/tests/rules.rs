//! ルールの流れ(R-030〜R-091)を、決まった局面から確かめる。

mod common;

use common::{apply, give, main_p1, must, names};
use game_boardgame_frontier::frontier::rules::Command;
use game_boardgame_frontier::frontier::{
    geometry, standings, waiting_for, Answer, Building, BuildingKind, Bundle, CloseReason, Config,
    Event, Game, HexId, Layout, Phase, PlanKind, Resource, Resume, Seat, Title, VertexId,
};

const P1: Seat = Seat::P1;
const P2: Seat = Seat::P2;
const P3: Seat = Seat::P3;

fn put(g: &mut Game, seat: Seat, at: u32, kind: BuildingKind) {
    g.vertices[VertexId(at).index().unwrap()] = Some(Building { owner: seat, kind });
}

/// 盤を空にして、BeforeRoll の p1 から始める。
fn bare(players: u8) -> Game {
    let mut g = main_p1(players);
    g.vertices = [None; 54];
    g.edges = [None; 72];
    g.phase = Phase::BeforeRoll;
    g
}

#[test]
fn 生産は席の順で_宿場町は2枚_砂嵐のタイルは生産しない() {
    // h1(銅10)の角 v1 v5 v9 v13 v8 v4、h7(香10)の角 v11 v16 v21 v26 v20 v15
    let mut g = bare(3);
    put(&mut g, P2, 1, BuildingKind::Town);
    put(&mut g, P1, 9, BuildingKind::Camp);
    put(&mut g, P3, 16, BuildingKind::Camp);
    let g2 = must(g.clone(), Command::Rig { a: 4, b: 6 }).0;
    let (g2, events) = must(g2, Command::Roll { seat: P1 });
    assert_eq!(
        events,
        vec![
            Event::Rolled {
                seat: P1,
                a: 4,
                b: 6,
                sum: 10
            },
            Event::Produced {
                seat: P1,
                cards: "copper=1".parse().unwrap()
            },
            Event::Produced {
                seat: P2,
                cards: "copper=2".parse().unwrap()
            },
            Event::Produced {
                seat: P3,
                cards: "spice=1".parse().unwrap()
            },
        ]
    );
    assert_eq!(g2.phase, Phase::Main);
    // 砂嵐を h1 に置くと、h1 は生産しない
    g.storm = HexId(1);
    let g3 = must(g, Command::Rig { a: 5, b: 5 }).0;
    let (_, events) = must(g3, Command::Roll { seat: P1 });
    assert_eq!(names(&events), ["Rolled", "Produced"]);
}

#[test]
fn 銀行が足りないとき_2席なら誰にも配らず_1席なら残りを全部() {
    let mut g = bare(3);
    put(&mut g, P2, 1, BuildingKind::Town); // h1 銅10
    put(&mut g, P1, 9, BuildingKind::Camp); // h1 銅10
    put(&mut g, P3, 16, BuildingKind::Town); // h7 香10
    give(&mut g, P2, "copper=18,spice=19");
    let g = must(g, Command::Rig { a: 5, b: 5 }).0;
    let (g, events) = must(g, Command::Roll { seat: P1 });
    assert_eq!(
        events,
        vec![
            Event::Rolled {
                seat: P1,
                a: 5,
                b: 5,
                sum: 10
            },
            Event::Produced {
                seat: P3,
                cards: "spice=1".parse().unwrap()
            },
            Event::Shortage {
                resource: Resource::Copper,
                owed: 3
            },
        ]
    );
    assert_eq!(g.bank.get(Resource::Spice), 0);
    assert_eq!(g.bank.get(Resource::Copper), 2);
}

#[test]
fn 七で捨てる席がなければすぐ砂嵐_奪うと元の局面へ() {
    let mut g = bare(3);
    put(&mut g, P2, 1, BuildingKind::Camp);
    give(&mut g, P2, "cloth=1");
    let g = must(g, Command::Rig { a: 1, b: 6 }).0;
    let (g, events) = must(g, Command::Roll { seat: P1 });
    assert_eq!(names(&events), ["Rolled"]);
    assert_eq!(
        g.phase,
        Phase::Storm {
            resume: Resume::Main
        }
    );
    assert_eq!(waiting_for(&g), vec![P1]);
    let (g, events) = must(
        g,
        Command::Raid {
            seat: P1,
            at: HexId(1),
            victim: game_boardgame_frontier::frontier::Victim::Seat(P2),
        },
    );
    assert_eq!(
        events[1],
        Event::Stole {
            thief: P1,
            victim: P2,
            card: Some(Resource::Cloth)
        }
    );
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(g.seat(P1).hand.get(Resource::Cloth), 1);
}

#[test]
fn 買った手番には使えず_次の手番にサイコロの前の衛兵で砂嵐を動かしてサイコロの前へ戻る() {
    let mut g = bare(2);
    put(&mut g, P1, 1, BuildingKind::Camp);
    put(&mut g, P2, 3, BuildingKind::Camp);
    g.phase = Phase::Main;
    give(&mut g, P1, "cloth=1,water=1,copper=1");
    let g = must(
        g,
        Command::Stack {
            kind: PlanKind::Guard,
        },
    )
    .0;
    let (g, _) = must(g, Command::Buy { seat: P1 });
    assert_eq!(g.seat(P1).fresh, vec![PlanKind::Guard]);
    let (g, events) = apply(g, Command::Guard { seat: P1 });
    assert!(format!("{events:?}").contains("NoCard"));
    let g = must(g, Command::Pass { seat: P1 }).0;
    assert_eq!(g.seat(P1).ready, vec![PlanKind::Guard]);
    let g = must(g, Command::Rig { a: 1, b: 1 }).0;
    let g = must(g, Command::Roll { seat: P2 }).0;
    let g = must(g, Command::Pass { seat: P2 }).0;
    assert_eq!(
        (g.turn, g.current, g.phase.clone()),
        (3, P1, Phase::BeforeRoll)
    );
    let (g, events) = must(g, Command::Guard { seat: P1 });
    assert_eq!(
        events,
        vec![Event::GuardPlayed {
            seat: P1,
            guards: 1
        }]
    );
    assert_eq!(
        g.phase,
        Phase::Storm {
            resume: Resume::BeforeRoll
        }
    );
    let (g, _) = must(
        g,
        Command::Raid {
            seat: P1,
            at: HexId(5),
            victim: game_boardgame_frontier::frontier::Victim::Nobody,
        },
    );
    assert_eq!(g.phase, Phase::BeforeRoll);
    assert!(g.plan_played);
}

#[test]
fn 守備隊は3枚で取り_同数では奪えず_多くで奪う() {
    let mut g = bare(2);
    g.phase = Phase::Main;
    g.seats[0].guards = 2;
    g.seats[1].guards = 3;
    g.seats[0].ready = vec![PlanKind::Guard; 2];
    g.garrison = Some(P2);
    let (g1, events) = must(g.clone(), Command::Guard { seat: P1 });
    assert_eq!(names(&events), ["GuardPlayed"]);
    assert_eq!(g1.garrison, Some(P2));
    g.seats[0].guards = 3;
    let (g2, events) = must(g, Command::Guard { seat: P1 });
    assert_eq!(
        events[1],
        Event::TitleChanged {
            title: Title::Garrison,
            from: Some(P2),
            to: Some(P1),
            size: 4
        }
    );
    assert_eq!(g2.garrison, Some(P1));
}

#[test]
fn 敷石は2本まで費用なしで置き_置き終えたら元の局面へ() {
    let mut g = main_p1(4);
    g.seats[0].ready = vec![PlanKind::Paving];
    let (g, events) = must(g, Command::Paving { seat: P1 });
    assert_eq!(names(&events), ["PavingPlayed"]);
    let Phase::FreeTrails {
        left: 2,
        resume: Resume::Main,
        ..
    } = g.phase
    else {
        panic!("{:?}", g.phase);
    };
    let mut g = g;
    let mut built = 0;
    while matches!(g.phase, Phase::FreeTrails { .. }) {
        let me = waiting_for(&g)[0];
        let c = game_boardgame_frontier::frontier::choices(
            &game_boardgame_frontier::frontier::view(
                &g,
                Some(game_boardgame_frontier::frontier::Role::Seat(me)),
            ),
            me,
        )
        .into_iter()
        .next()
        .unwrap();
        let (next, events) = must(g, c);
        g = next;
        built += 1;
        assert_eq!(
            events[0],
            match &events[0] {
                Event::TrailBuilt { seat, at, .. } => Event::TrailBuilt {
                    seat: *seat,
                    at: *at,
                    free: true
                },
                other => panic!("{other:?}"),
            }
        );
        if built == 2 {
            assert!(events.contains(&Event::FreeTrailsEnded {
                seat: P1,
                placed: 2
            }));
        }
    }
    assert_eq!(built, 2);
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(g.seat(P1).hand, Bundle::EMPTY);
}

#[test]
fn 豊作と買い占め() {
    let mut g = main_p1(4);
    g.seats[0].ready = vec![PlanKind::Plenty, PlanKind::Hoard];
    give(&mut g, P2, "cloth=2");
    give(&mut g, Seat::P4, "cloth=1");
    let (g1, events) = must(
        g.clone(),
        Command::Plenty {
            seat: P1,
            cards: "salt=1,copper=1".parse().unwrap(),
        },
    );
    assert_eq!(names(&events), ["PlentyPlayed"]);
    assert_eq!(g1.seat(P1).hand.to_string(), "salt=1,copper=1");
    let (g2, events) = must(
        g,
        Command::Hoard {
            seat: P1,
            resource: Resource::Cloth,
        },
    );
    assert_eq!(
        events,
        vec![Event::Hoarded {
            seat: P1,
            resource: Resource::Cloth,
            taken: vec![(P2, 2), (P3, 0), (Seat::P4, 1)]
        }]
    );
    assert_eq!(g2.seat(P1).hand.get(Resource::Cloth), 3);
    assert_eq!(g2.spent, vec![PlanKind::Hoard]);
}

#[test]
fn 申し出_受けた1人と成立_全員の拒否で閉じる_取り下げ() {
    let mut g = main_p1(4);
    give(&mut g, P1, "salt=2");
    give(&mut g, P2, "spice=1");
    give(&mut g, P3, "spice=1");
    let offer = Command::Offer {
        seat: P1,
        give: "salt=1".parse().unwrap(),
        get: "spice=1".parse().unwrap(),
    };
    let g = must(g, offer.clone()).0;
    assert_eq!(waiting_for(&g), vec![P1, P2, P3, Seat::P4]);
    let g = must(g, Command::Accept { seat: P2 }).0;
    let g = must(g, Command::Accept { seat: P3 }).0;
    let g = must(g, Command::Reject { seat: Seat::P4 }).0;
    assert_eq!(waiting_for(&g), vec![P1]);
    let Phase::Trade { offer: o } = &g.phase else {
        panic!()
    };
    assert_eq!(
        o.answers,
        [
            Answer::Rejected,
            Answer::Accepted,
            Answer::Accepted,
            Answer::Rejected
        ]
    );
    let (g, events) = must(
        g,
        Command::Deal {
            seat: P1,
            partner: P3,
        },
    );
    assert_eq!(names(&events), ["Traded"]);
    assert_eq!(g.seat(P1).hand.to_string(), "salt=1,spice=1");
    assert_eq!(g.seat(P3).hand.to_string(), "salt=1");
    // 全員の拒否
    let mut g = must(g, offer.clone()).0;
    for s in [P2, P3, Seat::P4] {
        g = must(g, Command::Reject { seat: s }).0;
    }
    assert_eq!(g.phase, Phase::Main);
    // 取り下げ(答えが残っていても)
    let g = must(g, offer.clone()).0;
    let (g, events) = must(g, Command::Withdraw { seat: P1 });
    assert_eq!(
        events,
        vec![Event::OfferClosed {
            seat: P1,
            reason: CloseReason::Withdrawn
        }]
    );
    assert_eq!(g.offers, 3);
    let (_, events) = apply(g, offer);
    assert!(format!("{events:?}").contains("TooManyOffers"));
}

#[test]
fn 全員が断ると_all_rejected_で閉じる() {
    let mut g = main_p1(2);
    give(&mut g, P1, "salt=1");
    let g = must(
        g,
        Command::Offer {
            seat: P1,
            give: "salt=1".parse().unwrap(),
            get: "spice=1".parse().unwrap(),
        },
    )
    .0;
    let (g, events) = must(g, Command::Reject { seat: P2 });
    assert_eq!(
        events,
        vec![
            Event::Answered {
                seat: P2,
                accept: false
            },
            Event::OfferClosed {
                seat: P1,
                reason: CloseReason::AllRejected
            },
        ]
    );
    assert_eq!(g.phase, Phase::Main);
}

#[test]
fn 市場の交易は市場なし4_3対1の市場_その資源だけ2対1() {
    let mut g = bare(2);
    g.phase = Phase::Main;
    give(&mut g, P1, "salt=4,copper=4");
    let bank = |give| Command::Bank {
        seat: P1,
        give,
        get: Resource::Water,
    };
    let (_, e) = must(g.clone(), bank(Resource::Copper));
    assert_eq!(
        e,
        vec![Event::BankTraded {
            seat: P1,
            give: Resource::Copper,
            count: 4,
            get: Resource::Water
        }]
    );
    // v16 は e23 の 3:1 の市場
    let mut any = g.clone();
    put(&mut any, P1, 16, BuildingKind::Camp);
    let (_, e) = must(any.clone(), bank(Resource::Copper));
    assert!(matches!(e[0], Event::BankTraded { count: 3, .. }));
    // v1 は e1 の copper 2:1 の市場。salt は 4:1 のまま
    let mut only = g.clone();
    put(&mut only, P1, 1, BuildingKind::Camp);
    let (_, e) = must(only.clone(), bank(Resource::Copper));
    assert!(matches!(e[0], Event::BankTraded { count: 2, .. }));
    let (_, e) = must(only.clone(), bank(Resource::Salt));
    assert!(matches!(e[0], Event::BankTraded { count: 4, .. }));
}

#[test]
fn 記念碑を買ったその手番に目標点で勝つ() {
    let mut g = main_p1(3);
    g.config.target = 3; // 初期配置の 2 点 + 記念碑 1
    give(&mut g, P1, "cloth=1,water=1,copper=1");
    g.seats[1].ready = vec![PlanKind::Monument];
    g.deck.retain(|k| *k != PlanKind::Monument);
    g.deck.insert(0, PlanKind::Monument);
    let (g, events) = must(g, Command::Buy { seat: P1 });
    assert_eq!(
        names(&events),
        ["Bought", "Revealed", "Revealed", "Won", "Finished"]
    );
    assert_eq!(
        events[1],
        Event::Revealed {
            seat: P1,
            monuments: 1
        }
    );
    assert_eq!(
        events[2],
        Event::Revealed {
            seat: P2,
            monuments: 1
        }
    );
    assert_eq!(events[3], Event::Won { seat: P1, vp: 3 });
    // p2 も 3 点だが、勝者が単独の先頭
    assert_eq!(
        events[4],
        Event::Finished {
            result: "p1_win".into(),
            ranking: "p1>p2>p3".into()
        }
    );
    assert_eq!(
        g.phase,
        Phase::Over {
            result: "p1_win".into()
        }
    );
    let st = standings(&g).unwrap();
    assert_eq!(st.metrics[0], ("vp_p1".to_string(), 3));
    assert_eq!(st.metrics.last().unwrap(), &("turns".to_string(), 1));
    let (_, events) = apply(g, Command::Pass { seat: P1 });
    assert!(format!("{events:?}").contains("GameOver"));
}

#[test]
fn 他人の手番に目標点に届いた席は_自分の手番の始めに勝つ() {
    let mut g = main_p1(3);
    g.config.target = 3;
    g.seats[1].ready = vec![PlanKind::Monument];
    // p2 は 3 点だが p1 の手番なので勝たない
    let (g, events) = must(g, Command::Pass { seat: P1 });
    assert_eq!(
        names(&events),
        ["TurnEnded", "TurnStarted", "Revealed", "Won", "Finished"]
    );
    assert_eq!(events[1], Event::TurnStarted { turn: 2, seat: P2 });
    assert_eq!(
        g.phase,
        Phase::Over {
            result: "p2_win".into()
        }
    );
}

#[test]
fn 手番の上限で打ち切り_同点は同じ組() {
    let mut g = Game::new(Config {
        players: 3,
        seed: 9,
        layout: Layout::Fixed,
        target: 10,
        max_turns: 3,
    });
    g = common::finish_setup(g);
    g.seats[2].ready = vec![PlanKind::Monument];
    for seat in [P1, P2, P3] {
        let g2 = must(g, Command::Rig { a: 1, b: 1 }).0;
        let g2 = must(g2, Command::Roll { seat }).0;
        let (g2, events) = must(g2, Command::Pass { seat });
        g = g2;
        if seat == P3 {
            assert_eq!(names(&events), ["TurnEnded", "Revealed", "Finished"]);
            assert_eq!(
                events[2],
                Event::Finished {
                    result: "timeout".into(),
                    ranking: "p3>p1=p2".into()
                }
            );
        }
    }
    assert_eq!(
        g.phase,
        Phase::Over {
            result: "timeout".into()
        }
    );
    assert_eq!(g.turn, 3);
}

#[test]
fn 初期配置は折り返しの順で_2巡目は最初の資源() {
    let g = Game::new(Config {
        players: 3,
        seed: 1,
        layout: Layout::Fixed,
        target: 10,
        max_turns: 0,
    });
    let mut order = Vec::new();
    let mut g = g;
    while g.turn == 0 {
        let me = waiting_for(&g);
        assert_eq!(me.len(), 1);
        if matches!(g.phase, Phase::Setup { camped: None, .. }) {
            order.push(me[0]);
        }
        let c = game_boardgame_frontier::frontier::choices(
            &game_boardgame_frontier::frontier::view(
                &g,
                Some(game_boardgame_frontier::frontier::Role::Seat(me[0])),
            ),
            me[0],
        )
        .into_iter()
        .next()
        .unwrap();
        let (next, events) = must(g, c);
        if order.len() > 3 && names(&events) == ["Camped"] {
            panic!("2 巡目なのに最初の資源がない");
        }
        g = next;
    }
    assert_eq!(order, vec![P1, P2, P3, P3, P2, P1]);
    assert_eq!(
        (g.turn, g.current, g.phase.clone()),
        (1, P1, Phase::BeforeRoll)
    );
    let _ = geometry();
}
