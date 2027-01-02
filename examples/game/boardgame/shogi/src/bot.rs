//! 対戦の遊び手(SPEC 10 章)。状態だけを見て手を選ぶ純粋関数。
//!
//! 同じ評価の手は全部返す。どれを指すかは呼ぶ側が自分の乱数で決める(画面とテストで同じ関数を使うため)。

use crate::shogi::{Man, Move, Piece, Position, Shogi, Side, Square};

/// 遊び手の種類。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Strategy {
    /// 合法手の全部
    Random,
    /// 1手指した直後の評価が最も高い手(取り返されるかは見ない)
    Taker,
    /// 自分の手と相手の応手を読み、その先は盤の駒の取り合いを読む
    Reader,
}

/// 詰みの値。早い詰みほど大きくする。
const MATE: i32 = 1_000_000;
/// 評価の上限より大きい値。
const INFINITY: i32 = 2_000_000;

/// 選んだ手。決着の後は空。
pub fn best(state: &Shogi, strategy: Strategy) -> Vec<Move> {
    let moves = state.legal_moves();
    let p = &state.position;
    let mut best = 1 - INFINITY;
    let mut out = Vec::new();
    for mv in ordered(p, moves) {
        let next = p.apply(mv).0;
        let value = match strategy {
            Strategy::Random => 0,
            Strategy::Taker => -evaluate(&next),
            // 一度現れた局面に戻る手は、千日手に近づくので 0 と見る
            Strategy::Reader if state.history.iter().any(|s| s.position == next) => 0,
            // 今の最善と同じ値までは正しく求め、それより低い手は途中で打ち切る
            Strategy::Reader => -search(&next, 1, 1, -INFINITY, -(best - 1)),
        };
        if value > best {
            best = value;
            out.clear();
        }
        if value == best {
            out.push(mv);
        }
    }
    out
}

/// 手で増える駒の値。
fn gain(p: &Position, mv: Move) -> i32 {
    match mv {
        Move::Drop { .. } => 0,
        Move::Go { from, to, promote } => {
            let taken = p.at(to).map_or(0, |m| value(m) + held(m.piece));
            let grown = p.at(from).filter(|_| promote).map_or(0, |m| {
                let promoted = true;
                value(Man { promoted, ..m }) - value(m)
            });
            taken + grown
        }
    }
}

/// 得をする手を先にする(打ち切りが早くなる)。同じ得なら安い駒を先にする。
fn ordered(p: &Position, mut moves: Vec<Move>) -> Vec<Move> {
    moves.sort_by_cached_key(|&mv| {
        let cost = match mv {
            Move::Go { from, .. } => p.at(from).map_or(0, value),
            Move::Drop { .. } => 0,
        };
        match gain(p, mv) {
            0 => 0,
            gain => cost - 100 * gain,
        }
    });
    moves
}

/// 手番の側から見た値(アルファ・ベータ法)。
fn search(p: &Position, depth: u8, ply: i32, mut alpha: i32, beta: i32) -> i32 {
    let leaf = depth == 0;
    if leaf {
        // 取らないこともできるので、今の評価を下限にする
        if p.in_check(p.turn) && p.legal_moves().is_empty() {
            return ply - MATE;
        }
        alpha = alpha.max(evaluate(p));
        if alpha >= beta {
            return alpha;
        }
    }
    let moves = if leaf {
        let mut takes = p.board_moves();
        takes.retain(|mv| p.at(mv.to()).is_some());
        takes
    } else {
        p.legal_moves()
    };
    if moves.is_empty() && !leaf {
        return ply - MATE;
    }
    for mv in ordered(p, moves) {
        let next = p.apply(mv).0;
        let depth = depth.saturating_sub(1);
        alpha = alpha.max(-search(&next, depth, ply + 1, -beta, -alpha));
        if alpha >= beta {
            break;
        }
    }
    alpha
}

/// 手番の側から見た、駒の値と位置の差。
fn evaluate(p: &Position) -> i32 {
    let kings = Side::BOTH.map(|s| p.king(s));
    let total = |side: Side| {
        let board: i32 = p
            .men()
            .filter(|(_, m)| m.side == side)
            .map(|(at, m)| value(m) + place(at, m, kings))
            .sum();
        let hand = p.hands.iter(side);
        board + hand.map(|(q, n)| held(q) * i32::from(n)).sum::<i32>()
    };
    total(p.turn) - total(p.turn.other())
}

/// 盤の駒の値(歩 = 100)。
fn value(man: Man) -> i32 {
    match (man.piece, man.promoted) {
        (Piece::Pawn, false) => 100,
        (Piece::Lance, false) => 300,
        (Piece::Knight, false) => 350,
        (Piece::Silver, false) => 500,
        (Piece::Bishop, false) => 800,
        (Piece::Rook, false) => 1_000,
        (Piece::Bishop, true) => 1_100,
        (Piece::Rook, true) => 1_300,
        (Piece::Gold, _) | (_, true) => 600,
        (Piece::King, _) => 0,
    }
}

/// 持ち駒の値。どこにでも打てる分、盤にあるときより少し高い。
fn held(piece: Piece) -> i32 {
    let promoted = false;
    let side = Side::Sente;
    value(Man {
        side,
        piece,
        promoted,
    }) * 11
        / 10
}

/// 位置の値。両方の玉に近い金銀と成駒・進んだ歩・奥の段の自分の玉を少し高く見る。
fn place(at: Square, man: Man, kings: [Option<Square>; 2]) -> i32 {
    // 玉までの近さ 0〜8
    let near = |side: Side| {
        kings[side as usize].map_or(0, |k| {
            8 - (k.file() - at.file())
                .abs()
                .max((k.rank() - at.rank()).abs())
        })
    };
    let depth = man.side.depth(at);
    match (man.piece, man.promoted) {
        (Piece::King, _) => 8 * depth,
        (Piece::Pawn, false) => 3 * (9 - depth),
        (Piece::Gold | Piece::Silver, _) | (_, true) => {
            4 * near(man.side.other()) + 4 * near(man.side)
        }
        (Piece::Rook | Piece::Bishop | Piece::Knight | Piece::Lance, false) => 0,
    }
}
