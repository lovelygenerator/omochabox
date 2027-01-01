//! 不変条件(SPEC 11 章 I-01〜I-04・I-06)。テストから使う。I-05 は直前の操作を見るのでテスト側で確かめる。

use crate::duel::{Card, Duel, Phase, Seat, ROUNDS, TOTAL};

/// 1つの状態で成り立つ不変条件。
/// I-02 の「開いた札と重ならない」は、手札が減るだけで増えないこと(テストの `check_op`)と合わせて確かめる。
pub fn invariants(s: &Duel) -> Result<(), String> {
    if s.phase == Phase::Ready {
        return Ok(());
    }
    // I-01: 賞品の合計は動かない
    let prize = s.prize.map_or(0, Card::value);
    let total = s.scores[0] + s.scores[1] + s.carry + prize + s.prizes.sum();
    if total != TOTAL {
        return Err(format!("I-01: 合計 {total} ≠ {TOTAL}: {s:?}"));
    }
    for seat in Seat::BOTH {
        let i = seat.index();
        // I-02: 出した札は手札にない。手札 + 出した札 + 開いた札(これまでの回の数)= 8 枚
        if s.played[i].is_some_and(|c| s.hands[i].has(c)) {
            return Err(format!("I-02: {seat} の出した札が手札にある: {s:?}"));
        }
        let opened = match s.phase {
            Phase::Finished => ROUNDS,
            _ => s.round - 1,
        };
        let count = s.hands[i].len() + u8::from(s.played[i].is_some()) + opened;
        if count != ROUNDS {
            return Err(format!("I-02: {seat} の札が {count} 枚: {s:?}"));
        }
    }
    // I-03: 手札の枚数の差は、出した札の有無の差
    let played = |i: usize| i32::from(s.played[i].is_some());
    let hand = |i: usize| i32::from(s.hands[i].len());
    if hand(0) - hand(1) != played(1) - played(0) {
        return Err(format!("I-03: 手札の枚数: {s:?}"));
    }
    // I-06: 回は 1〜8、まだめくっていない賞品は 8 − 回
    if !(1..=ROUNDS).contains(&s.round) || s.prizes.len() != ROUNDS - s.round {
        return Err(format!("I-06: 回 {} と山 {:?}", s.round, s.prizes));
    }
    // 札を待っている間は賞品がめくられている。決着の後はない
    if (s.phase == Phase::Bidding) != s.prize.is_some() {
        return Err(format!("賞品: {:?} {:?}", s.phase, s.prize));
    }
    Ok(())
}
