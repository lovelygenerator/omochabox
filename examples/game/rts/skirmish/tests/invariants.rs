//! 不変条件(SPEC 11 章)・網羅(1.1)・公平さ(1.1・5.2)・霧(1.1)。

mod common;

use common::{mirror, random, Match, Strategy};
use game_rts_skirmish::check;
use game_rts_skirmish::skirmish::rules::{Command, Rules};
use game_rts_skirmish::skirmish::{
    Battlefield, Event, Ignore, Role, Team, UnitId, Verdict, INCOME_EVERY,
};
use omochabox::{RuleSet, Scope, Visibility};
use omochabox_runtime::testing::{Driver, Fuzz, Op, Tally};

fn check_op(
    op: Op<'_, Command>,
    before: &Battlefield,
    after: &Battlefield,
    events: &[Event],
) -> Result<(), String> {
    check::invariants(after)?;
    let rule = match op {
        Op::Rule(name) => Some(name),
        _ => None,
    };
    // I-06: 決着の後のステップは何も変えない
    if rule.is_some() && before.verdict().is_some() && (before != after || !events.is_empty()) {
        return Err("I-06: 決着の後のステップで状態が変わった".into());
    }
    // I-04 の逆向きは、決着のルールの後とコマンドの後で成り立つ
    if matches!(op, Op::Command(_)) || rule == Some("judge") {
        check::undecided_is_alive(after)?;
    }
    // I-07: お金が変わるのは、受け付けた生産(費用を払う)と時間のルール(収入)だけ
    for team in Team::ALL {
        let (b, a) = (before.base(team).money, after.base(team).money);
        let expected = match op {
            Op::Command(Command::Train { team: t, kind })
                if *t == team && events.iter().any(|e| matches!(e, Event::Queued { .. })) =>
            {
                b - kind.def().cost
            }
            Op::Rule("time")
                if before.verdict().is_none() && after.tick().is_multiple_of(INCOME_EVERY) =>
            {
                b + 1
            }
            _ => b,
        };
        if a != expected {
            return Err(format!("I-07: {team} のお金 {b} → {a}({expected} のはず)"));
        }
    }
    // コマンドは位置・体力を変えない(SPEC 4 章。仕込みの spawn は除く)
    if let Op::Command(c) = op {
        let moved = before.units().iter().any(|u| {
            after
                .unit(u.id)
                .is_none_or(|v| v.pos != u.pos || v.hp != u.hp)
        });
        if !matches!(c, Command::Spawn { .. }) && moved {
            return Err("コマンドがユニットの位置か体力を変えた".into());
        }
    }
    // I-08: 見える陣営はルールの初めの配置から作り直した値と同じ
    if rule.is_some() {
        check::seen_matches(before, events)?;
    }
    Ok(())
}

/// コマンドのユニットの id を置き換える(対応がなければそのまま)。
fn map_unit(c: Command, f: impl Fn(UnitId) -> Option<UnitId>) -> Command {
    let m = |u: UnitId| f(u).unwrap_or(u);
    match c {
        Command::Move { team, unit, x, y } => Command::Move {
            team,
            unit: m(unit),
            x,
            y,
        },
        Command::Attack { team, unit, x, y } => Command::Attack {
            team,
            unit: m(unit),
            x,
            y,
        },
        Command::Stop { team, unit } => Command::Stop {
            team,
            unit: m(unit),
        },
        other => other,
    }
}

#[test]
fn ランダムな操作でも不変条件が守られる() {
    // 全コマンド・全理由が出たかは tests/coverage.rs で、台本と合わせて確かめる
    Fuzz::<Rules>::new()
        .seeds(1..=20)
        .steps(1500)
        .command(random)
        .check_op(check_op)
        .run();
}

#[test]
fn 遊び手どうしの対戦でも不変条件が守られ_決着がつく() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=4)
        .steps(12_000)
        .policy(Match::new(Strategy::Mixed, Strategy::Rush))
        .stop_on_finished()
        .check_op(check_op)
        .run();
    println!("mixed 対 rush: {}", Tally::of(&runs));
    assert!(
        runs.iter().all(|r| r.result().is_some()),
        "決着しない対戦がある"
    );
}

/// 公平さ: 操作を点対称に映して陣営を入れ替えると、結果も入れ替わる(1.1)。
#[test]
fn 点対称に映した対戦は結果も入れ替わる() {
    for (red, blue) in [
        (Strategy::Rush, Strategy::Mixed),
        (Strategy::Counter, Strategy::Turtle),
    ] {
        let runs = Fuzz::<Rules>::new()
            .seeds(1..=3)
            .steps(12_000)
            .policy(Match::new(red, blue))
            .stop_on_finished()
            .determinism(false)
            .round_trip(false)
            .run();
        for run in runs {
            // 同じティックに両方の陣営で作られると、id の振られる順が映した対戦では入れ替わる。
            // 陣営ごとの「何番目に作られたか」で id を対応させる
            let made = |events: &[Event], team: Team| -> Vec<UnitId> {
                events
                    .iter()
                    .filter_map(|e| match *e {
                        Event::Trained { unit, team: t, .. }
                        | Event::Spawned { unit, team: t, .. }
                            if t == team =>
                        {
                            Some(unit)
                        }
                        _ => None,
                    })
                    .collect()
            };
            let original = [made(&run.events, Team::Red), made(&run.events, Team::Blue)];
            let mut d = Driver::<Rules>::new(Battlefield::default());
            let mut mirrored: Vec<Event> = Vec::new();
            let mut at = 0;
            for (step, c) in &run.commands {
                while at < *step {
                    mirrored.extend(d.step());
                    at += 1;
                }
                let c = mirror(c);
                let c = map_unit(c, |unit| {
                    Team::ALL.into_iter().find_map(|t| {
                        let n = original[t.index()].iter().position(|u| *u == unit)?;
                        made(&mirrored, t.other()).get(n).copied()
                    })
                });
                mirrored.extend(d.command(c));
            }
            while d.state().verdict().is_none() && at < u64::from(run.state.tick()) + 10 {
                d.step();
                at += 1;
            }
            let flipped = match run.state.verdict() {
                Some(Verdict::RedWin) => Some(Verdict::BlueWin),
                Some(Verdict::BlueWin) => Some(Verdict::RedWin),
                other => other,
            };
            assert_eq!(
                d.state().verdict(),
                flipped,
                "{red:?} 対 {blue:?} シード {}",
                run.seed
            );
            assert_eq!(d.state().tick(), run.state.tick());
        }
    }
}

/// 霧: 陣営から見えるイベントは、自分の出来事か、`seen` に自分が入るものだけ(1.1)。
#[test]
fn 陣営から見える出来事は霧の内側だけ() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=2)
        .steps(6_000)
        .policy(Match::new(Strategy::Counter, Strategy::Mixed))
        .determinism(false)
        .round_trip(false)
        .run();
    let mut hidden = 0;
    for run in &runs {
        for e in &run.events {
            for team in Team::ALL {
                let role = Role::Seat(team);
                let visible = match Rules::event_scope(e) {
                    Scope::All => true,
                    Scope::Only(roles) => roles.contains(&role),
                    Scope::Redacted { .. } => panic!("伏せた形は使わない"),
                };
                let allowed = match *e {
                    Event::Trained { seen, .. }
                    | Event::Spotted { seen, .. }
                    | Event::Attacked { seen, .. }
                    | Event::Died { seen, .. } => seen.has(team),
                    Event::BaseHit { .. } | Event::Finished { .. } => true,
                    Event::Spawned { .. } => false,
                    Event::Queued { team: t, .. }
                    | Event::MoveOrdered { team: t, .. }
                    | Event::AttackOrdered { team: t, .. }
                    | Event::Stopped { team: t, .. }
                    | Event::Arrived { team: t, .. }
                    | Event::Ignored { team: t, .. } => t == team,
                };
                assert_eq!(visible, allowed, "{e:?} を {team} から");
                if !visible {
                    hidden += 1;
                }
            }
        }
    }
    assert!(hidden > 0, "霧で隠れた出来事が1つもない");
}

#[test]
fn 決着の後の操作は無視される() {
    let mut s = Battlefield::default();
    let mut ev = Vec::new();
    // 時間切れまで進める(何もしなければ拠点の体力が同じで引き分け)
    while s.verdict().is_none() {
        s = Rules::step(s).collect_into(&mut ev);
    }
    assert_eq!(s.verdict(), Some(Verdict::Draw));
    let out = Rules::handle(
        s,
        Command::Train {
            team: Team::Red,
            kind: game_rts_skirmish::skirmish::Kind::Infantry,
        },
    );
    assert_eq!(
        out.events,
        vec![Event::Ignored {
            team: Team::Red,
            reason: Ignore::Finished
        }]
    );
}
