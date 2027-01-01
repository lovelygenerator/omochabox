//! 戦闘の計算と、通常の敵とヌシの振る舞いの違い(SPEC 1.4・B-014〜B-016・K-01・K-02)。

use omochabox::{Rng, RuleSet};
use omochabox_runtime::testing::Driver;
use tutorial_errand::battle::rules::{Command, Rules};
use tutorial_errand::battle::{foe_action, Battle, Event, FoeAction, Side};
use tutorial_errand::check;
use tutorial_errand::data::{Foe, Hero};

fn driver(foe: Foe, hero: Hero) -> Driver<'static, Rules> {
    Driver::<Rules>::new(Battle::new(hero, foe, Rng::new(1)))
        .check(|_, _, after, _| check::battle(after))
}

fn foe_hits(events: &[Event]) -> Vec<u16> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Hit {
                by: Side::Foe,
                damage,
            } => Some(*damage),
            _ => None,
        })
        .collect()
}

#[test]
fn 通常の敵は攻撃しかしない() {
    for foe in [Foe::Slime, Foe::Wolf] {
        let mut b = Battle::new(Hero::default(), foe, Rng::new(1));
        for turn in 0..10 {
            b.turn = turn;
            assert_eq!(foe_action(&b), FoeAction::Attack, "{foe} の {turn} 回目");
        }
    }
}

#[test]
fn ヌシは3回目ごとに力をためて次に強く攻撃する() {
    let mut b = Battle::new(Hero::default(), Foe::Boss, Rng::new(1));
    let mut seq = Vec::new();
    for _ in 0..6 {
        let action = foe_action(&b);
        seq.push(action);
        // 行動の効果だけを真似る(ダメージは見ない)
        b.charged = action == FoeAction::Charge;
        b.turn += 1;
    }
    use FoeAction::*;
    assert_eq!(seq, [Attack, Attack, Charge, Smash, Attack, Charge]);
}

#[test]
fn ためた攻撃は2倍で防御すると半分になる() {
    let mut d = driver(
        Foe::Boss,
        Hero {
            sword: true,
            ..Hero::default()
        },
    );
    d.state_mut().charged = true;
    // K-02: max(1, 9 − 2) + 0〜2 の2倍 = 14〜18。防御で 7〜9
    let hit = foe_hits(d.command(Command::Defend))[0];
    assert!((7..=9).contains(&hit), "{hit}");
    assert!(!d.state().charged);
    d.state_mut().charged = true;
    let hit = foe_hits(d.command(Command::Attack))[0];
    assert!((14..=18).contains(&hit), "{hit}");
}

#[test]
fn ヌシはhpが半分を切ると一度だけ怒る() {
    let mut d = driver(
        Foe::Boss,
        Hero {
            sword: true,
            ..Hero::default()
        },
    );
    d.state_mut().foe_hp = 25;
    // 剣の攻撃は max(1, 10 − 3) + 0〜2 = 7〜9。25 → 16〜18 で、まだ半分(20)以下
    let events = d.command(Command::Attack).to_vec();
    assert!(events.contains(&Event::Enraged), "{events:?}");
    assert!(d.state().angry);
    let events = d.command(Command::Attack).to_vec();
    assert!(!events.contains(&Event::Enraged));
}

#[test]
fn 通常の敵は怒らずヌシからは逃げられない() {
    let mut d = driver(Foe::Wolf, Hero::default());
    d.state_mut().foe_hp = 7;
    d.command(Command::Attack);
    assert!(!d.state().angry);
    let s = Battle::new(Hero::default(), Foe::Boss, Rng::new(1));
    let out = Rules::handle(s, Command::Run);
    assert_eq!(
        out.events,
        [Event::Ignored {
            reason: tutorial_errand::battle::Ignore::CannotRun
        }]
    );
}
