//! 不変条件(SPEC 11 章 I-01〜I-05)。テストから使う。I-06 は直前の操作を見るのでテスト側で確かめる。

use crate::paint::{Cell, Paint, Phase, Pos, Seat, DASH_COOLDOWN, DASH_TICKS, GAME_TICKS};

/// 1つの状態で成り立つ不変条件。
pub fn invariants(s: &Paint) -> Result<(), String> {
    if s.phase == Phase::Ready {
        return Ok(());
    }
    // I-01・I-02
    for seat in Seat::BOTH {
        let b = s.brush(seat);
        if s.cell(b.at) != Cell::Painted(seat) {
            return Err(format!(
                "I-01/02: {seat} の筆のマス {:?} が {:?}",
                b.at,
                s.cell(b.at)
            ));
        }
        // I-04
        if b.dash > DASH_TICKS
            || b.cooldown > DASH_COOLDOWN
            || (b.dash > 0 && b.cooldown < DASH_COOLDOWN - DASH_TICKS)
        {
            return Err(format!("I-04: {seat} の筆 {b:?}"));
        }
    }
    if s.brushes[0].at == s.brushes[1].at {
        return Err(format!("I-01: 2本が同じマス {:?}", s.brushes[0].at));
    }
    // I-03
    let rocks: Vec<Pos> = s.cells.positions(|&c| c == Cell::Rock);
    if rocks.len() != 8 || rocks.iter().any(|p| s.cell(p.mirror()) != Cell::Rock) {
        return Err(format!("I-03: 岩 {rocks:?}"));
    }
    // I-05
    if (s.phase == Phase::Finished) != (s.tick == GAME_TICKS) {
        return Err(format!("I-05: 局面 {:?} ティック {}", s.phase, s.tick));
    }
    Ok(())
}
