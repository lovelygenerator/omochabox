//! 不変条件(SPEC 11 章 I-01〜I-05)。テストから使う。I-06 は `Op::Step` を見るのでテスト側で確かめる。

use crate::frog::data::{lane_at, LaneKind, GOAL_Y, H, LANES, LIVES, TIME, W};
use crate::frog::{Crossing, End, Phase};

/// 1つの状態で成り立つ不変条件。
pub fn invariants(s: &Crossing) -> Result<(), String> {
    let f = s.frog;
    // I-01
    if f.x >= W || f.y >= H {
        return Err(format!("I-01: かえるが盤の外 {f:?}"));
    }
    if s.playing() && f.y == GOAL_Y {
        return Err(format!("I-01: 遊んでいる間に 10 行目 {f:?}"));
    }
    // I-02
    if s.playing() {
        if let Some(i) = lane_at(f.y) {
            let on = s.occupied(f.x, f.y);
            match LANES[i].kind {
                LaneKind::Road if on => return Err(format!("I-02: 車と重なった {f:?}")),
                LaneKind::River if !on => return Err(format!("I-02: 丸太の上にいない {f:?}")),
                _ => {}
            }
        }
    }
    // I-03
    if s.lives > LIVES || s.time_left > TIME {
        return Err(format!("I-03: 残機 {} 時間 {}", s.lives, s.time_left));
    }
    let all = s.nests.iter().all(|&n| n);
    let expected = match s.phase {
        Phase::Finished(End::Clear) => all && s.lives > 0,
        Phase::Finished(End::GameOver) => s.lives == 0 && !all,
        Phase::Ready | Phase::Playing => s.lives > 0 && !all,
    };
    if !expected {
        return Err(format!(
            "I-03: 局面 {:?} 残機 {} 巣 {:?}",
            s.phase, s.lives, s.nests
        ));
    }
    // I-04
    if let Some(fly) = s.dragonfly {
        if s.nests[usize::from(fly.nest)] || !(1..=40).contains(&fly.left) {
            return Err(format!("I-04: とんぼ {fly:?} 巣 {:?}", s.nests));
        }
    }
    Ok(())
}

/// 2つの状態の間で成り立つ不変条件(I-05: 得点は減らない)。
pub fn transition(before: &Crossing, after: &Crossing) -> Result<(), String> {
    if after.score < before.score {
        return Err(format!("I-05: 得点 {} → {}", before.score, after.score));
    }
    Ok(())
}
