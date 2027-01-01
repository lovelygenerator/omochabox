//! 不変条件(SPEC 11 章)。テストから使う。I-06 と B-I2 は直前の操作を見るのでテスト側で確かめる。

use crate::battle::{Battle, BattleEnd, BattlePhase};
use crate::data::{Hero, MAX_HP, MAX_POTIONS};
use crate::errand::{End, Errand, Phase, Quest};
use crate::field;

fn hero_ok(h: &Hero) -> Result<(), String> {
    if h.hp > MAX_HP || h.potions > MAX_POTIONS {
        return Err(format!("I-01: 勇者 {h:?}"));
    }
    Ok(())
}

/// 戦闘の状態の不変条件(B-I1・B-I3・B-I4)。単独の戦闘と、全体の戦闘中の両方で使う。
pub fn battle(b: &Battle) -> Result<(), String> {
    hero_ok(&b.hero)?;
    let def = b.def();
    if b.phase != BattlePhase::Ready && b.foe_hp > def.hp {
        return Err(format!("B-I1: 敵の HP {} > {}", b.foe_hp, def.hp));
    }
    let lost = b.phase == BattlePhase::Over(BattleEnd::Lost);
    if (b.hero.hp == 0) != lost {
        return Err(format!("B-I3: HP {} と局面 {:?}", b.hero.hp, b.phase));
    }
    if b.charged && !def.charges {
        return Err(format!("B-I4: 溜めを使わない敵 {:?} が溜めた", b.foe));
    }
    if b.angry && (!def.enrages || b.foe_hp > def.hp / 2) {
        return Err(format!("B-I4: 怒り {:?} HP {}", b.foe, b.foe_hp));
    }
    if matches!(b.phase, BattlePhase::Over(BattleEnd::Won { .. }))
        != (b.foe_hp == 0 && b.phase != BattlePhase::Ready)
    {
        return Err(format!("B-I1: 敵の HP {} と局面 {:?}", b.foe_hp, b.phase));
    }
    Ok(())
}

/// 全体の不変条件(I-01〜I-05)。
pub fn errand(s: &Errand) -> Result<(), String> {
    hero_ok(&s.hero)?;
    // I-01: HP 0 はゲームオーバーだけ
    let over = matches!(s.phase, Phase::Finished(End::GameOver { .. }));
    if (s.hero.hp == 0) != over {
        return Err(format!("I-01: HP {} と局面 {:?}", s.hero.hp, s.phase));
    }
    // I-02
    if let Some(at) = s.field_pos() {
        if !field::standable(at) {
            return Err(format!("I-02: 立てないマス {at:?}"));
        }
    }
    // I-03
    match &s.phase {
        Phase::Battle { at, battle: b } => {
            if s.rng.is_some() {
                return Err("I-03: 戦闘中に全体が乱数を持つ".into());
            }
            if !field::standable(*at) || !b.fighting() {
                return Err(format!("I-03: 戦闘 {:?} at {at:?}", b.phase));
            }
            if b.hero.gold != s.hero.gold || b.hero.sword != s.hero.sword {
                return Err(format!("I-03: 写し {:?} と勇者 {:?}", b.hero, s.hero));
            }
            battle(b)?;
        }
        _ if s.rng.is_none() => return Err("I-03: 戦闘の外で乱数がない".into()),
        _ => {}
    }
    // I-04: ヌシのマスにいて戦闘でないのは、薬草を持ってから
    if s.field_pos() == Some(field::boss_pos()) && s.quest < Quest::HaveHerb {
        return Err("I-04: 薬草なしでヌシのマスにいる".into());
    }
    // I-05
    let clear = s.phase == Phase::Finished(End::Clear);
    if clear != (s.quest == Quest::Done) {
        return Err(format!("I-05: 局面 {:?} 頼まれ事 {:?}", s.phase, s.quest));
    }
    Ok(())
}

/// 2つの状態の間の不変条件(I-04: 頼まれ事は戻らない)。
pub fn transition(before: &Errand, after: &Errand) -> Result<(), String> {
    if after.quest < before.quest {
        return Err(format!(
            "I-04: 頼まれ事 {:?} → {:?}",
            before.quest, after.quest
        ));
    }
    Ok(())
}
