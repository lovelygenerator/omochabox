//! 手順の数を、公表されている値と比べる(SPEC 12 章)。

use game_boardgame_shogi::shogi::{Ignore, Move, Piece, Position, Sfen};

/// (SFEN、1手・2手・… の手順の数)。値の出典:
/// - 始めの局面: <https://www.talkchess.com/forum/viewtopic.php?p=675086>
/// - ほか: <https://github.com/gunyarakun/python-shogi/blob/master/tests/perft_test.py>
const KNOWN: [(&str, &[u64]); 6] = [
    (
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1",
        &[30, 900, 25_470, 719_731, 19_861_490],
    ),
    // 王手・動けない駒・打つ手が多い
    (
        "l6nl/5+P1gk/2np1S3/p1p4Pp/3P2Sp1/1PPb2P1P/P5GS1/R8/LN4bKL w GR5pnsg 1",
        &[207, 28_684],
    ),
    // 1手の数が最大の局面
    (
        "R8/2K1S1SSk/4B4/9/9/9/9/9/1L1L1L3 b RBGSNLP3g3n17p 1",
        &[593],
    ),
    // 指せる手がない
    (
        "+R+N+SGKG+S+N+R/+B+N+SG+LG+S+N+B/P+LPP+LPP+LP/1P2P2P1/9/9/9/9/4k4 b 9P 200",
        &[0],
    ),
    ("r7k/6K2/7SP/4s2bb/9/9/9/9/9 b r4g2s4n4l17p 1", &[4]),
    (
        "l7l/5bS2/p1np5/6Sk1/4p2B1/PSpPPn1G1/1P1G2g1N/2+l6/L1KN1+r3 b R3Pgs7p 1",
        &[1],
    ),
];

fn position(sfen: &str) -> Position {
    sfen.parse::<Sfen>().unwrap().position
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
        for (sfen, counts) in KNOWN {
            for depth in levels.clone().filter(|d| *d <= counts.len()) {
                scope.spawn(move || {
                    let n = perft(&position(sfen), depth);
                    assert_eq!(n, counts[depth - 1], "{depth} 手: {sfen}");
                });
            }
        }
    });
}

#[test]
fn 手順の数が6つの局面で公表値と一致する() {
    check(1..=3);
}

#[test]
#[ignore = "重い(--release で)"]
fn 手順の数が始めの局面で公表値と一致する_4手と5手() {
    check(4..=5);
}

/// `judge`(1手を調べて理由を返す)と `legal_moves`(全部の手を作る)は別の書き方なので、食い違わないことを確かめる。
#[test]
fn 手を1つずつ調べた結果と合法手の一覧が一致する() {
    for (sfen, _) in KNOWN {
        let p = position(sfen);
        let boards = p.legal_moves().into_iter().step_by(7);
        let boards = boards.map(|mv| p.apply(mv).0);
        for p in std::iter::once(p.clone()).chain(boards) {
            let legal = p.legal_moves();
            let goes = Position::squares().flat_map(|from| {
                Position::squares()
                    .flat_map(move |to| [false, true].map(|promote| Move::Go { from, to, promote }))
            });
            let drops = Piece::HAND
                .into_iter()
                .flat_map(|piece| Position::squares().map(move |to| Move::Drop { piece, to }));
            let mut found = 0;
            for mv in goes.chain(drops) {
                let judged = p.judge(mv);
                assert_eq!(
                    judged.is_ok(),
                    legal.contains(&mv),
                    "{mv} {judged:?}: {p:?}"
                );
                assert_ne!(judged, Err(Ignore::GameOver));
                found += usize::from(judged.is_ok());
            }
            assert_eq!(found, legal.len(), "同じ手が2回ある: {p:?}");
        }
    }
}
