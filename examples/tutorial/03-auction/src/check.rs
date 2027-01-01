//! 不変条件(SPEC 11 章 I-01・I-03・I-06)。テストから使う。
//! I-02(払った額)はイベントを、I-04・I-05 は状態と直前の操作を見るのでテスト側で確かめる。

use crate::auction::{Auction, Phase, Seat, LOTS, MAX_PLAYERS};

/// 1つの状態で成り立つ不変条件。
pub fn invariants(s: &Auction) -> Result<(), String> {
    if s.phase == Phase::Ready {
        return Ok(());
    }
    // I-01: 人数の外の席は、所持金 0・入札なし・品なし
    for seat in (s.players..MAX_PLAYERS).map(Seat) {
        let i = seat.index();
        if s.coins[i] != 0 || s.bids[i].is_some() || !s.won[i].is_empty() {
            return Err(format!("I-01: 人数の外の {seat}: {s:?}"));
        }
    }
    // I-03: 入札額 ≤ 所持金
    for seat in s.seats() {
        let i = seat.index();
        if s.bids[i].is_some_and(|b| b > s.coins[i]) {
            return Err(format!(
                "I-03: {seat} の入札 {:?} > 所持金 {}",
                s.bids[i], s.coins[i]
            ));
        }
    }
    // I-06: 落札した品の数 ≤ 開いた回数
    let opened = match s.phase {
        Phase::Finished => LOTS,
        _ => s.round - 1,
    };
    let won: usize = s.won.iter().map(Vec::len).sum();
    if won > usize::from(opened) {
        return Err(format!("I-06: 落札 {won} > 開いた回数 {opened}"));
    }
    // 入札を待っている間は品がある。決着の後はない
    if (s.phase == Phase::Bidding) != s.lot.is_some() || !(1..=LOTS).contains(&s.round) {
        return Err(format!("品と回: {:?} {:?} {}", s.phase, s.lot, s.round));
    }
    Ok(())
}
