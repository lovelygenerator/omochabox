//! 対戦の遊び手(SPEC 10 章)。盤だけを見て手を選ぶ純粋関数。
//!
//! 同じ評価の手は全部返す。どれを指すかは呼ぶ側が自分の乱数で決める(画面とテストで同じ関数を使うため)。

use omochabox_kit::Coord;

use crate::gomoku::board::AXES;
use crate::gomoku::{Board, Gomoku, Point, Rule, Side};

/// 遊び手の種類。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Strategy {
    /// 置ける交点の全部
    Random,
    /// 自分の並びだけを伸ばす
    Builder,
    /// 自分の並びと相手の並びの両方を見る
    Guard,
    /// 4手先まで読む。四への受けのような決まった応手は、さらに先まで読む
    Reader,
}

/// 窓(続く5つの交点)に自分の石が n 個だけあるとき、そこに置く点数。
const ATTACK: [i32; 5] = [1, 10, 100, 1_000, 1_000_000];
/// 窓に相手の石が n 個だけあるとき、そこをふさぐ点数。
const DEFEND: [i32; 5] = [0, 8, 80, 800, 100_000];
/// この点数以上の交点があるときは、ほかの手を読まない(五を作るか、五を止めるか)。
const FORCED: i32 = 100_000;
/// 窓に片方の石が n 個だけあるときの、盤の評価。
const WINDOW: [i32; 5] = [0, 1, 10, 100, 1_000];
/// 勝ちの評価。早い勝ちほど高くするため、手数を引く。
const WIN: i32 = 1_000_000;
/// 1つの局面で読む手の数。
const WIDTH: usize = 10;
/// 決まった応手で伸ばすときの、読む手数の上限。
const MAX_PLY: i32 = 12;

/// 選んだ手(読む順)。決着の後は空。
pub fn best(state: &Gomoku, strategy: Strategy) -> Vec<Point> {
    let moves = state.legal_moves();
    let (board, side) = (&state.board, state.turn);
    match strategy {
        Strategy::Random => moves,
        Strategy::Builder => top(moves, |at, _| score(board, side, at).0),
        Strategy::Reader if state.board != Board::default() => {
            let (moves, _) = candidates(board, state.rule, side);
            top(moves, |at, best| {
                // 今の最善と同じ値までは正しく求め、それより低い手は途中で打ち切る
                value(board, state.rule, side, at, 3, 1, (best - 1, WIN))
            })
        }
        Strategy::Guard | Strategy::Reader => top(moves, |at, _| {
            let (attack, defend) = score(board, side, at);
            attack + defend
        }),
    }
}

/// 値が最大の手を全部返す。`value` には、これまでの最大を渡す。
fn top(moves: Vec<Point>, mut value: impl FnMut(Point, i32) -> i32) -> Vec<Point> {
    let mut best = 1 - WIN;
    let mut out = Vec::new();
    for at in moves {
        let v = value(at, best);
        if v > best {
            best = v;
            out.clear();
        }
        if v == best {
            out.push(at);
        }
    }
    out
}

/// `start` から `axis` の向きの窓にある、黒と白の石の数。盤からはみ出せば `None`。
fn window(board: &Board, start: (i32, i32), axis: (i32, i32)) -> Option<(usize, usize)> {
    // はみ出す窓は、先の端だけ見れば分かる
    board.look(start.0 + axis.0 * 4, start.1 + axis.1 * 4)?;
    let (mut black, mut white) = (0, 0);
    for n in 0..5 {
        match board.look(start.0 + axis.0 * n, start.1 + axis.1 * n)?.1 {
            Some(Side::Black) => black += 1,
            Some(Side::White) => white += 1,
            None => {}
        }
    }
    Some((black, white))
}

/// 空きの `at` に `side` が置く点数(伸ばす分・ふさぐ分)。`at` を含む窓を足す。
fn score(board: &Board, side: Side, at: Point) -> (i32, i32) {
    let (x, y) = at.xy();
    let (mut attack, mut defend) = (0, 0);
    for axis in AXES {
        for back in 0..5 {
            let start = (x - axis.0 * back, y - axis.1 * back);
            let Some((black, white)) = window(board, start, axis) else {
                continue;
            };
            let (own, other) = match side {
                Side::Black => (black, white),
                Side::White => (white, black),
            };
            if other == 0 {
                attack += ATTACK[own];
            }
            if own == 0 {
                defend += DEFEND[other];
            }
        }
    }
    (attack, defend)
}

/// 読む手(点数の高い順に `WIDTH` 個まで)と、五を作るか止めるかしかない局面か。
fn candidates(board: &Board, rule: Rule, side: Side) -> (Vec<Point>, bool) {
    let mut scored: Vec<(i32, Point)> = Board::points()
        .filter(|&at| board.at(at).is_none())
        .map(|at| {
            let (attack, defend) = score(board, side, at);
            (-(attack + defend), at)
        })
        .collect();
    scored.sort();
    let legal = |&(_, at): &(i32, Point)| board.is_legal(rule, side, at);
    let forced: Vec<Point> = scored
        .iter()
        .take_while(|s| -s.0 >= FORCED)
        .filter(|s| legal(s))
        .map(|s| s.1)
        .collect();
    if !forced.is_empty() {
        return (forced, true);
    }
    let moves = scored.iter().filter(|s| legal(s)).take(WIDTH);
    (moves.map(|s| s.1).collect(), false)
}

/// `side` が `at` に置いた値(アルファ・ベータ法)。
fn value(
    board: &Board,
    rule: Rule,
    side: Side,
    at: Point,
    depth: i32,
    ply: i32,
    (alpha, beta): (i32, i32),
) -> i32 {
    if board.wins(rule, side, at) {
        return WIN - ply;
    }
    let next = board.placed(side, at);
    -search(&next, rule, side.other(), depth, ply, (-beta, -alpha))
}

/// 手番の `side` から見た評価。
fn search(
    board: &Board,
    rule: Rule,
    side: Side,
    depth: i32,
    ply: i32,
    (mut alpha, beta): (i32, i32),
) -> i32 {
    if depth == 0 || ply >= MAX_PLY {
        return evaluate(board, side, ply);
    }
    let (moves, forced) = candidates(board, rule, side);
    if moves.is_empty() {
        return 0;
    }
    // 応手が決まっている局面は広がらないので、深さを使わない
    let depth = if forced { depth } else { depth - 1 };
    for at in moves {
        alpha = alpha.max(value(board, rule, side, at, depth, ply + 1, (alpha, beta)));
        if alpha >= beta {
            break;
        }
    }
    alpha
}

/// 読み終わりの評価。全部の窓を数える。手番の側に四があれば勝ち、相手に四が2つあれば負けとみなす
/// (見積もり。長連になる黒の四と、1か所で止まる2つの四は区別しない)。
fn evaluate(board: &Board, side: Side, ply: i32) -> i32 {
    let (mut sum, mut fours) = (0, [0, 0]);
    for at in Board::points() {
        for axis in AXES {
            let Some((black, white)) = window(board, at.xy(), axis) else {
                continue;
            };
            let (own, other) = match side {
                Side::Black => (black, white),
                Side::White => (white, black),
            };
            match (own, other) {
                // 禁じ手ありの黒の長連は、窓が五つで埋まっても勝ちではない
                (5, _) | (_, 5) => {}
                // 次に置けるので、自分の並びを少し重くする
                (n, 0) => {
                    sum += WINDOW[n] * 3 / 2;
                    fours[0] += i32::from(n == 4);
                }
                (0, n) => {
                    sum -= WINDOW[n];
                    fours[1] += i32::from(n == 4);
                }
                _ => {}
            }
        }
    }
    match fours {
        [own, _] if own > 0 => WIN - ply - 1,
        [_, other] if other > 1 => ply + 2 - WIN,
        _ => sum,
    }
}
