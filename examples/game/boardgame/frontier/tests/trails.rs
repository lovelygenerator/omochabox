//! 街道の長さ(K-30)と隊商路の判定(K-31・R-031)。

mod common;

use game_boardgame_frontier::frontier::check::route_holder;
use game_boardgame_frontier::frontier::rules::Command;
use game_boardgame_frontier::frontier::{
    edge_between, Building, BuildingKind, Bundle, Event, Game, Phase, Seat, Title, VertexId,
};

/// h1 の輪(北から時計回り)。
const H1: [u32; 6] = [1, 5, 9, 13, 8, 4];
/// h3 の輪。
const H3: [u32; 6] = [3, 7, 11, 15, 10, 6];
/// h17 の輪。
const H17: [u32; 6] = [40, 45, 49, 52, 48, 44];
/// h19 の輪。
const H19: [u32; 6] = [42, 47, 51, 54, 50, 46];

/// 頂点の列に沿って街道を置く。
fn path(game: &mut Game, seat: Seat, vertices: &[u32]) {
    for w in vertices.windows(2) {
        let e = edge_between(VertexId(w[0]), VertexId(w[1]))
            .unwrap_or_else(|| panic!("v{} と v{} は隣でない", w[0], w[1]));
        game.edges[e.index().unwrap()] = Some(seat);
    }
}

fn build(game: &mut Game, seat: Seat, at: u32) {
    game.vertices[VertexId(at).index().unwrap()] = Some(Building {
        owner: seat,
        kind: BuildingKind::Camp,
    });
}

/// 輪の先頭から n 本の道筋の頂点。
fn arc(ring: &[u32; 6], n: usize) -> Vec<u32> {
    (0..=n).map(|i| ring[i % 6]).collect()
}

#[test]
fn 街道の長さの表() {
    let p1 = Seat::P1;
    // (説明, 街道の頂点の列の集まり, 他人の建物, 期待値)
    type Case = (&'static str, Vec<Vec<u32>>, Vec<u32>, u8);
    let cases: Vec<Case> = vec![
        ("街道なし", vec![], vec![], 0),
        ("1 本", vec![vec![1, 5]], vec![], 1),
        ("一本道 5", vec![arc(&H1, 5)], vec![], 5),
        (
            "Y 字(各枝 2)",
            vec![vec![1, 5, 9, 13, 8], vec![9, 14, 10]],
            vec![],
            4,
        ),
        ("輪 6", vec![arc(&H1, 6)], vec![], 6),
        ("輪 6 + 尾 1", vec![arc(&H1, 6), vec![13, 18]], vec![], 7),
        (
            "分断された街道 3 と 2",
            vec![arc(&H1, 3), arc(&H3, 2)],
            vec![],
            3,
        ),
        (
            "一本道 5 の途中に他人の野営地",
            vec![arc(&H1, 5)],
            vec![9],
            3,
        ),
        ("一本道 5 の端に他人の野営地", vec![arc(&H1, 5)], vec![1], 5),
        // 輪の頂点に他人の野営地: その頂点を両端にした道筋は 6 本(端にはあってよい)
        ("他人の野営地で切れた輪", vec![arc(&H1, 6)], vec![9], 6),
        (
            "輪 + 尾で、輪の付け根に他人の野営地",
            vec![arc(&H1, 6), vec![13, 18]],
            vec![13],
            6,
        ),
    ];
    for (name, paths, others, want) in cases {
        let mut g = Game::default();
        for p in &paths {
            path(&mut g, p1, p);
        }
        for v in &others {
            build(&mut g, Seat::P2, *v);
        }
        assert_eq!(g.trail_length(p1), want, "{name}");
    }
}

#[test]
fn 自分の建物は道筋を切らない() {
    let mut g = Game::default();
    path(&mut g, Seat::P1, &arc(&H1, 5));
    build(&mut g, Seat::P1, 9);
    assert_eq!(g.trail_length(Seat::P1), 5);
}

#[test]
fn 隊商路の判定の表() {
    // (説明, 今の持ち主, 席ごとの道筋の長さ(輪の弧), p1 の弧の途中を切る他人の建物, 期待)
    struct Case {
        name: &'static str,
        holder: Option<Seat>,
        lengths: [usize; 3],
        cut_p1: bool,
        want: Option<Seat>,
    }
    let cases = [
        Case {
            name: "誰も 5 に届かない",
            holder: None,
            lengths: [4, 4, 3],
            cut_p1: false,
            want: None,
        },
        Case {
            name: "5 で初めて取る",
            holder: None,
            lengths: [5, 4, 0],
            cut_p1: false,
            want: Some(Seat::P1),
        },
        Case {
            name: "持ち主の同点は持ち続ける",
            holder: Some(Seat::P1),
            lengths: [5, 5, 0],
            cut_p1: false,
            want: Some(Seat::P1),
        },
        Case {
            name: "持ち主より長くなったら移る",
            holder: Some(Seat::P1),
            lengths: [5, 6, 0],
            cut_p1: false,
            want: Some(Seat::P2),
        },
        Case {
            name: "分断で失い、単独最長へ移る",
            holder: Some(Seat::P1),
            lengths: [5, 5, 0],
            cut_p1: true,
            want: Some(Seat::P2),
        },
        Case {
            name: "分断で失い、残りが同点なら脇に置く",
            holder: Some(Seat::P1),
            lengths: [5, 5, 5],
            cut_p1: true,
            want: None,
        },
        Case {
            name: "脇から単独最長が取る",
            holder: None,
            lengths: [5, 6, 5],
            cut_p1: false,
            want: Some(Seat::P2),
        },
        Case {
            name: "脇の同点は誰も取らない",
            holder: None,
            lengths: [5, 5, 0],
            cut_p1: false,
            want: None,
        },
    ];
    let rings = [H1, H17, H19];
    for c in cases {
        let mut g = Game::default();
        for (i, n) in c.lengths.iter().enumerate() {
            if *n > 0 {
                path(&mut g, Seat::from_index(i), &arc(&rings[i], *n));
            }
        }
        if c.cut_p1 {
            build(&mut g, Seat::P4, 9); // p1 の弧 v1-v5-v9-v13-v8-v4 を 2 と 3 に分ける
        }
        assert_eq!(route_holder(&g, c.holder), c.want, "{}", c.name);
        // K-31 は今の状態に何度かけても同じ(I-06)
        assert_eq!(route_holder(&g, c.want), c.want, "{} の冪等", c.name);
    }
}

#[test]
fn 野営地で持ち主の街道が分断されると単独最長の席へ移る() {
    let mut g = Game {
        phase: Phase::Main,
        turn: 1,
        current: Seat::P2,
        ..Game::default()
    };
    path(&mut g, Seat::P1, &arc(&H1, 5));
    path(&mut g, Seat::P3, &arc(&H17, 5));
    build(&mut g, Seat::P1, 1);
    build(&mut g, Seat::P3, 40);
    g.route = Some(Seat::P1);
    // p2 は v14 に野営地と v14-v9 の街道を持ち、v9 に野営地を建てる
    build(&mut g, Seat::P2, 14);
    path(&mut g, Seat::P2, &[14, 9]);
    g.seats[1].hand = "salt=1,spice=1,cloth=1,water=1".parse::<Bundle>().unwrap();
    g.bank = g.bank.minus(&g.seats[1].hand);
    // v14 と v9 は隣なので、距離の規則で置けない
    let (g2, events) = common::apply(
        g.clone(),
        Command::Camp {
            seat: Seat::P2,
            at: VertexId(9),
        },
    );
    assert!(matches!(events[0], Event::Ignored { .. }));
    assert_eq!(g2, g);
    // 隣の野営地を外すと置ける。p1 は 3、p3 は 5 → p3 が単独最長で取る
    g.vertices[VertexId(14).index().unwrap()] = None;
    let (g, events) = common::must(
        g,
        Command::Camp {
            seat: Seat::P2,
            at: VertexId(9),
        },
    );
    assert_eq!(
        events,
        vec![
            Event::Camped {
                seat: Seat::P2,
                at: VertexId(9)
            },
            Event::TitleChanged {
                title: Title::TradeRoute,
                from: Some(Seat::P1),
                to: Some(Seat::P3),
                size: 5
            },
        ]
    );
    assert_eq!(g.route, Some(Seat::P3));
}
