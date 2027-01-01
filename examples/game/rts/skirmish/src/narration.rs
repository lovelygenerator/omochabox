//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。

use crate::skirmish::rules::Rules;
use crate::skirmish::{
    view, Battlefield, Event, Ignore, Kind, Order, Role, Team, Verdict, View, BASE_HP,
};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::{Narrate, NarrateAs};

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
pub const ENTRIES: &[Entry] = &[Entry::with_roles::<SkirmishText>("skirmish")];

/// 小競り合い(`skirmish`)の表示。
pub struct SkirmishText;

fn team(t: Team) -> &'static str {
    match t {
        Team::Red => "赤",
        Team::Blue => "青",
    }
}

fn kind(k: Kind) -> &'static str {
    match k {
        Kind::Infantry => "歩兵",
        Kind::Archer => "弓兵",
        Kind::Cavalry => "騎兵",
    }
}

fn ignore(r: Ignore) -> &'static str {
    match r {
        Ignore::NoMoney => "お金が足りない",
        Ignore::QueueFull => "生産の列がいっぱい",
        Ignore::UnitCap => "ユニットの上限",
        Ignore::UnknownUnit => "そのユニットはいない",
        Ignore::NotYours => "相手のユニット",
        Ignore::Finished => "決着の後",
    }
}

fn verdict(v: Verdict) -> &'static str {
    match v {
        Verdict::RedWin => "赤の勝ち",
        Verdict::BlueWin => "青の勝ち",
        Verdict::Draw => "引き分け",
    }
}

impl Narrate for SkirmishText {
    type Rules = Rules;
    const STEP: &'static str = "t";

    fn event(e: &Event) -> String {
        match *e {
            Event::Queued { team: t, kind: k } => format!("{}が{}の生産を頼んだ", team(t), kind(k)),
            Event::MoveOrdered { unit, to, .. } => format!("{unit}は{to}へ向かう"),
            Event::AttackOrdered { unit, to, .. } => format!("{unit}は{to}へ進撃する"),
            Event::Stopped { unit, .. } => format!("{unit}は止まった"),
            Event::Trained {
                unit,
                team: t,
                kind: k,
                at,
                ..
            } => format!("{unit}({}の{})が{at}に現れた", team(t), kind(k)),
            Event::Spotted { unit, enemy, .. } => format!("{unit}は{enemy}を見つけて向かう"),
            Event::Arrived { unit, at, .. } => format!("{unit}は{at}に着いた"),
            Event::Attacked {
                attacker,
                target,
                damage,
                ..
            } => format!("{attacker}が{target}を攻撃({damage})"),
            Event::BaseHit { team: t, damage } => {
                format!("{}の拠点が攻撃を受けた({damage})", team(t))
            }
            Event::Died {
                unit,
                team: t,
                kind: k,
                ..
            } => format!("{unit}({}の{})は倒れた", team(t), kind(k)),
            Event::Finished {
                verdict: v,
                red,
                blue,
            } => format!("決着: {}(拠点 赤 {} / 青 {})", verdict(v), red.0, blue.0),
            Event::Spawned {
                unit,
                team: t,
                kind: k,
                at,
            } => format!("{unit}({}の{})を{at}に置いた", team(t), kind(k)),
            Event::Ignored { team: t, reason } => {
                format!("({}の操作を無視: {})", team(t), ignore(reason))
            }
        }
    }

    /// 細かい出来事: 命令の受け付け・着いた・見つけた・個々の攻撃・拠点への攻撃。
    fn minor(e: &Event, _: &Battlefield) -> bool {
        matches!(
            e,
            Event::MoveOrdered { .. }
                | Event::AttackOrdered { .. }
                | Event::Stopped { .. }
                | Event::Arrived { .. }
                | Event::Spotted { .. }
                | Event::Attacked { .. }
                | Event::BaseHit { .. }
        )
    }

    fn state(s: &Battlefield) -> Vec<String> {
        lines(&view(s, None))
    }
}

impl NarrateAs for SkirmishText {
    fn state_as(s: &Battlefield, role: &Role) -> Vec<String> {
        lines(&view(s, Some(*role)))
    }
}

/// 見え方を行にする(`show`)。
pub fn lines(v: &View) -> Vec<String> {
    let mut out = Vec::new();
    for t in Team::ALL {
        let b = &v.bases[t.index()];
        let mut line = format!("{}の拠点 {}/{}", team(t), b.hp.0, BASE_HP.0);
        if let Some(money) = b.money {
            line.push_str(&format!(" お金 {money}"));
        }
        if let Some((queue, progress)) = &b.queue {
            if queue.is_empty() {
                line.push_str(" 生産なし");
            } else {
                let names: Vec<&str> = queue.iter().map(|k| kind(*k)).collect();
                line.push_str(&format!(" 生産 {}({progress})", names.join("・")));
            }
        }
        out.push(line);
    }
    for u in &v.units {
        let order = match u.order {
            Order::Idle => "待機".to_string(),
            Order::MoveTo(p) => format!("{p}へ移動"),
            Order::AttackMove(p) => format!("{p}へ進撃"),
        };
        out.push(format!(
            "{}({}の{}) {} 体力 {}/{} {} 待ち {}",
            u.id,
            team(u.team),
            kind(u.kind),
            u.pos,
            u.hp.0,
            u.kind.def().hp.0,
            order,
            u.cooldown
        ));
    }
    if let Some(v) = v.verdict {
        out.push(format!("決着: {}", verdict(v)));
    }
    out
}
