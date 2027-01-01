//! 不変条件(SPEC 11 章)。テストの `Fuzz` と手書きのテストが使う。仕様なので、変えるときはレビューする。

use crate::skirmish::{
    Battlefield, Event, Team, BASE_HP, FIELD_H, FIELD_W, QUEUE_MAX, TIME_LIMIT, UNIT_CAP,
};

/// 1つの状態で成り立つ不変条件(I-01〜I-03・I-05 と I-04 の一部)。
pub fn invariants(s: &Battlefield) -> Result<(), String> {
    let units = s.units();
    // I-01
    if units.windows(2).any(|p| p[0].id >= p[1].id) {
        return Err("I-01: ユニットが id の昇順でない".into());
    }
    for u in units {
        if u.hp.0 == 0 || u.hp > u.kind.def().hp {
            return Err(format!("I-01: {} の体力 {} が範囲の外", u.id, u.hp.0));
        }
        if u.id.0 == 0 || u.id.0 > s.next_id() {
            return Err(format!("I-01: {} が次の id {} を超える", u.id, s.next_id()));
        }
        // I-02
        if !(0..=FIELD_W).contains(&u.pos.x) || !(0..=FIELD_H).contains(&u.pos.y) {
            return Err(format!("I-02: {} が戦場の外 {}", u.id, u.pos));
        }
        // I-05
        if u.cooldown > u.kind.def().cooldown {
            return Err(format!("I-05: {} の待ち {}", u.id, u.cooldown));
        }
    }
    for team in Team::ALL {
        let base = s.base(team);
        // I-03
        if base.queue.len() > QUEUE_MAX {
            return Err(format!("I-03: {team} の列が {}", base.queue.len()));
        }
        if s.headcount(team) > UNIT_CAP {
            return Err(format!(
                "I-03: {team} のユニットと列が {}",
                s.headcount(team)
            ));
        }
        let limit = base.queue.first().map_or(1, |k| k.def().build);
        if base.progress >= limit {
            return Err(format!("I-03: {team} の進み具合 {}", base.progress));
        }
        // I-04(体力の範囲)
        if base.hp > BASE_HP {
            return Err(format!("I-04: {team} の拠点の体力 {}", base.hp.0));
        }
    }
    // I-04(決着していれば、拠点が壊れたか時間切れ)
    if s.verdict().is_some()
        && !(s.base(Team::Red).hp.is_zero()
            || s.base(Team::Blue).hp.is_zero()
            || s.tick() >= TIME_LIMIT)
    {
        return Err("I-04: 拠点が残り時間もあるのに決着している".into());
    }
    Ok(())
}

/// I-04 の逆向き: 決着していない ⇒ 両方の拠点が残り、時間も残る(決着のルールの後で確かめる)。
pub fn undecided_is_alive(s: &Battlefield) -> Result<(), String> {
    let alive = !s.base(Team::Red).hp.is_zero() && !s.base(Team::Blue).hp.is_zero();
    if s.verdict().is_none() && !(alive && s.tick() < TIME_LIMIT) {
        return Err("I-04: 決着すべき状態なのに決着していない".into());
    }
    Ok(())
}

/// I-08: 出来事の `seen` が、そのルールの初めの配置 `before` から作り直した値と一致する。
pub fn seen_matches(before: &Battlefield, events: &[Event]) -> Result<(), String> {
    let pos_of = |id| before.unit(id).map(|u| (u.pos, u.team));
    for e in events {
        let (seen, expected) = match *e {
            Event::Trained { team, at, seen, .. } => (seen, before.seen_at(at, team)),
            Event::Spotted { unit, seen, .. } | Event::Died { unit, seen, .. } => {
                let (pos, team) = pos_of(unit).ok_or("I-08: いないユニットの出来事")?;
                (seen, before.seen_at(pos, team))
            }
            Event::Attacked {
                attacker,
                target,
                seen,
                ..
            } => {
                let (ap, at) = pos_of(attacker).ok_or("I-08: いない攻撃者")?;
                let (tp, tt) = pos_of(target).ok_or("I-08: いない攻撃先")?;
                (seen, before.seen_at(ap, at).union(before.seen_at(tp, tt)))
            }
            _ => continue,
        };
        if seen != expected {
            return Err(format!("I-08: {e:?} の見える陣営は {expected:?} のはず"));
        }
    }
    Ok(())
}
