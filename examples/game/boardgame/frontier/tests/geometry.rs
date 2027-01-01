//! 盤の識別子(K-50)と盤の生成(K-41)。

mod common;

use game_boardgame_frontier::frontier::board::{FIXED_NUMBERS, FIXED_TERRAIN};
use game_boardgame_frontier::frontier::rules::Command;
use game_boardgame_frontier::frontier::{
    edge_between, geometry, Board, Config, EdgeId, Game, Layout, Seat, Terrain, VertexId, EDGES,
    HEXES, VERTICES,
};

/// 10 章のタイルの角の頂点(北から時計回り)。
const CORNERS: [[usize; 6]; HEXES] = [
    [1, 5, 9, 13, 8, 4],
    [2, 6, 10, 14, 9, 5],
    [3, 7, 11, 15, 10, 6],
    [8, 13, 18, 23, 17, 12],
    [9, 14, 19, 24, 18, 13],
    [10, 15, 20, 25, 19, 14],
    [11, 16, 21, 26, 20, 15],
    [17, 23, 29, 34, 28, 22],
    [18, 24, 30, 35, 29, 23],
    [19, 25, 31, 36, 30, 24],
    [20, 26, 32, 37, 31, 25],
    [21, 27, 33, 38, 32, 26],
    [29, 35, 40, 44, 39, 34],
    [30, 36, 41, 45, 40, 35],
    [31, 37, 42, 46, 41, 36],
    [32, 38, 43, 47, 42, 37],
    [40, 45, 49, 52, 48, 44],
    [41, 46, 50, 53, 49, 45],
    [42, 47, 51, 54, 50, 46],
];

/// 10 章のタイルの軸座標。
const AXIAL: [(i32, i32); HEXES] = [
    (0, -2),
    (1, -2),
    (2, -2),
    (-1, -1),
    (0, -1),
    (1, -1),
    (2, -1),
    (-2, 0),
    (-1, 0),
    (0, 0),
    (1, 0),
    (2, 0),
    (-2, 1),
    (-1, 1),
    (0, 1),
    (1, 1),
    (-2, 2),
    (-1, 2),
    (0, 2),
];

#[test]
fn 頂点54_辺72_外周30で_タイルの角の表が10章と一致する() {
    let g = geometry();
    assert_eq!(g.vertex_xy.len(), VERTICES);
    assert_eq!(g.ends.len(), EDGES);
    for h in 0..HEXES {
        let corners: Vec<usize> = g.corners[h].iter().map(|v| v + 1).collect();
        assert_eq!(corners, CORNERS[h].to_vec(), "h{} の角", h + 1);
        assert_eq!(g.axial[h], AXIAL[h], "h{} の軸座標", h + 1);
    }
    // 外周: タイル1枚だけに属する辺
    let outer = (0..EDGES)
        .filter(|&e| {
            let (a, b) = g.ends[e];
            g.corners
                .iter()
                .filter(|c| c.contains(&a) && c.contains(&b))
                .count()
                == 1
        })
        .count();
    assert_eq!(outer, 30);
}

#[test]
fn 頂点の行は10章の区切りと一致する() {
    let g = geometry();
    let rows = [
        (1, 3),
        (4, 7),
        (8, 11),
        (12, 16),
        (17, 21),
        (22, 27),
        (28, 33),
        (34, 38),
        (39, 43),
        (44, 47),
        (48, 51),
        (52, 54),
    ];
    for (lo, hi) in rows {
        let y = g.vertex_xy[lo - 1].0;
        for v in lo..=hi {
            assert_eq!(g.vertex_xy[v - 1].0, y, "v{v} の行");
        }
        if hi < VERTICES {
            assert_ne!(g.vertex_xy[hi].0, y, "v{} は次の行", hi + 1);
        }
    }
}

#[test]
fn 市場の辺は10章の頂点を結ぶ() {
    let table = [
        (1, 1, 4),
        (5, 3, 6),
        (23, 16, 21),
        (49, 33, 38),
        (72, 51, 54),
        (68, 49, 52),
        (55, 39, 44),
        (24, 17, 22),
    ];
    for (e, a, b) in table {
        assert_eq!(
            edge_between(VertexId(a), VertexId(b)),
            Some(EdgeId(e)),
            "e{e} = v{a}, v{b}"
        );
    }
}

#[test]
fn 決まった盤は10章の地形と数字() {
    let b = Board::fixed();
    assert_eq!(b.terrain, FIXED_TERRAIN);
    assert_eq!(b.terrain[9], Terrain::Dunes);
    assert_eq!(b.number[9], 0);
    assert_eq!(b.number[0], 10);
    assert_eq!(b.number[18], 2);
    let numbers: Vec<u8> = b.number.iter().copied().filter(|n| *n != 0).collect();
    assert_eq!(numbers, FIXED_NUMBERS.to_vec());
}

#[test]
fn 無作為な盤は同じシードで同じ盤_地形と数字の数は変わらない() {
    for seed in [0, 1, 2, 77, u64::MAX] {
        let a = Board::random(seed);
        assert_eq!(a, Board::random(seed));
        let mut t = a.terrain;
        t.sort();
        let mut f = FIXED_TERRAIN;
        f.sort();
        assert_eq!(t, f);
        let dunes = a.terrain.iter().position(|t| *t == Terrain::Dunes).unwrap();
        assert_eq!(a.number[dunes], 0);
        let mut n: Vec<u8> = a.number.iter().copied().filter(|n| *n != 0).collect();
        n.sort();
        let mut m = FIXED_NUMBERS.to_vec();
        m.sort();
        assert_eq!(n, m);
    }
    assert_ne!(Board::random(1), Board::random(2));
}

#[test]
fn 無作為な盤は違う操作列でも同じ盤() {
    let config = Config {
        players: 3,
        seed: 42,
        layout: Layout::Random,
        target: 10,
        max_turns: 0,
    };
    let a = common::finish_setup(Game::new(config));
    let mut b = Game::new(config);
    b = common::must(b, Command::Rig { a: 3, b: 4 }).0;
    b = common::must(
        b,
        Command::Grant {
            seat: Seat::P2,
            cards: "salt=3".parse().unwrap(),
        },
    )
    .0;
    let b = common::finish_setup(b);
    assert_eq!(a.board, b.board);
    assert_eq!(a.board, Board::random(42));
    // 砂嵐は砂丘から始まる
    assert_eq!(a.storm, a.board.dunes());
}
