//! 手順の数を、公表されている値と比べる(SPEC 12 章)。

use game_boardgame_chess::chess::{Fen, Ignore, Move, Piece, Position};

/// (FEN、1手・2手・… の手順の数)。
/// 値の出典: <https://www.chessprogramming.org/Perft_Results>
const KNOWN: [(&str, [u64; 5]); 6] = [
    (
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        [20, 400, 8_902, 197_281, 4_865_609],
    ),
    (
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        [48, 2_039, 97_862, 4_085_603, 193_690_690],
    ),
    (
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        [14, 191, 2_812, 43_238, 674_624],
    ),
    (
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        [6, 264, 9_467, 422_333, 15_833_292],
    ),
    (
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        [44, 1_486, 62_379, 2_103_487, 89_941_194],
    ),
    (
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        [46, 2_079, 89_890, 3_894_594, 164_075_551],
    ),
];

fn position(fen: &str) -> Position {
    fen.parse::<Fen>().unwrap().position
}

fn perft(p: &Position, depth: usize) -> u64 {
    let moves = p.legal_moves();
    if depth == 1 {
        return moves.len() as u64;
    }
    moves
        .into_iter()
        .map(|mv| perft(&p.apply(mv).0, depth - 1))
        .sum()
}

fn check(levels: std::ops::RangeInclusive<usize>) {
    std::thread::scope(|scope| {
        for (fen, counts) in KNOWN {
            let levels = levels.clone();
            scope.spawn(move || {
                for depth in levels {
                    let n = perft(&position(fen), depth);
                    assert_eq!(n, counts[depth - 1], "{depth} 手: {fen}");
                }
            });
        }
    });
}

#[test]
fn 手順の数が6つの局面で公表値と一致する() {
    check(1..=3);
}

#[test]
#[ignore = "重い(--release で)"]
fn 手順の数が6つの局面で公表値と一致する_4手() {
    check(4..=4);
}

/// `judge`(1手を調べて理由を返す)と `legal_moves`(全部の手を作る)は別の書き方なので、食い違わないことを確かめる。
#[test]
fn 手を1つずつ調べた結果と合法手の一覧が一致する() {
    for (fen, _) in KNOWN {
        let p = position(fen);
        let boards = p.legal_moves().into_iter().map(|mv| p.apply(mv).0);
        for p in std::iter::once(p.clone()).chain(boards) {
            let mut legal = p.legal_moves();
            let promotions = [None, Some(Piece::Queen), Some(Piece::Knight)];
            for from in Position::squares() {
                for to in Position::squares() {
                    for promotion in promotions {
                        let mv = Move {
                            from,
                            to,
                            promotion,
                        };
                        let listed = legal.contains(&mv);
                        let judged = p.judge(mv);
                        assert_eq!(judged.is_ok(), listed, "{mv} {judged:?}: {p:?}");
                        assert_ne!(judged, Err(Ignore::GameOver));
                    }
                }
            }
            legal.retain(|mv| !promotions.contains(&mv.promotion));
            assert!(legal
                .iter()
                .all(|mv| [Some(Piece::Rook), Some(Piece::Bishop)].contains(&mv.promotion)));
        }
    }
}
