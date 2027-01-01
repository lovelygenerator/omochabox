//! 小競り合い(RTS)を Godot に見せる薄いクラス。ルールは書かない。
//!
//! `SkirmishSim` は、見る人(`set_viewer`)に見えるものだけを GDScript に渡す。
//! - 出来事は `Visibility::event_as` を通してからシグナルにする
//! - 状態はゲームの見え方の関数 `view` から作る。相手の命令(行き先)は見えていても渡さない
//! - ユニットは数が多いので、1体 `UNIT_STRIDE` 個の整数を並べた `PackedInt32Array` で渡す

use std::str::FromStr;

use game_rts_skirmish::bot::{Bot, Strategy};
use game_rts_skirmish::skirmish::rules::Rules;
use game_rts_skirmish::skirmish::{
    view, Battlefield, Event, Kind, Order, Pos, Role, Team, Unit, BASE_HP, BASE_RADIUS, FIELD_H,
    FIELD_W,
};
use godot::prelude::*;
use omochabox::{Arg, Visibility};
use omochabox_godot::{message, Host, Present, PresentAs};
use omochabox_runtime::scenario;
use omochabox_runtime::sync::state_hash;

struct Skirmish;

#[gdextension]
unsafe impl ExtensionLibrary for Skirmish {}

/// 相手役が考える間隔(ティック)。
const BOT_THINK: u64 = 5;
/// 霧のマスの大きさ(戦場の点)。
const FOG_CELL: i32 = 16;
/// 審判の名前(役割には含まれない)。
const REFEREE: &str = "referee";

/// `units` の1体ぶんの並び: id・陣営・種類・x・y・体力・命令(0 待機 / 1 移動 / 2 進撃)・行き先の x・y。
const UNIT_STRIDE: usize = 9;

fn point(p: Pos) -> Vector2i {
    Vector2i::new(p.x, p.y)
}

fn kind_index(kind: Kind) -> i32 {
    Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0) as i32
}

/// `viewer` に見えるユニット1体ぶん。命令は、自分のユニットか、全部見える人(観戦者・審判)のときだけ渡す。
fn unit_row(u: &Unit, viewer: Option<&Role>) -> [i32; UNIT_STRIDE] {
    let hidden = matches!(viewer, Some(Role::Seat(team)) if *team != u.team);
    let (order, goal) = match u.order {
        _ if hidden => (0, u.pos),
        Order::Idle => (0, u.pos),
        Order::MoveTo(goal) => (1, goal),
        Order::AttackMove(goal) => (2, goal),
    };
    [
        u.id.0 as i32,
        u.team.index() as i32,
        kind_index(u.kind),
        u.pos.x,
        u.pos.y,
        u.hp.0 as i32,
        order,
        goal.x,
        goal.y,
    ]
}

struct SkirmishView;

impl Present for SkirmishView {
    type Rules = Rules;

    fn event(event: &Event) -> VarDictionary {
        let mut d = VarDictionary::new();
        let mut team_of = |team: Team| d.set("team", team.index() as i64);
        match *event {
            Event::Queued { team, kind } => {
                team_of(team);
                d.set("kind", kind_index(kind));
            }
            Event::MoveOrdered { team, unit, to } | Event::AttackOrdered { team, unit, to } => {
                team_of(team);
                d.set("unit", i64::from(unit.0));
                d.set("to", point(to));
            }
            Event::Stopped { team, unit } => {
                team_of(team);
                d.set("unit", i64::from(unit.0));
            }
            Event::Trained {
                unit,
                team,
                kind,
                at,
                ..
            }
            | Event::Spawned {
                unit,
                team,
                kind,
                at,
            } => {
                team_of(team);
                d.set("unit", i64::from(unit.0));
                d.set("kind", kind_index(kind));
                d.set("at", point(at));
            }
            Event::Spotted { unit, enemy, .. } => {
                d.set("unit", i64::from(unit.0));
                d.set("enemy", i64::from(enemy.0));
            }
            Event::Arrived { team, unit, at } => {
                team_of(team);
                d.set("unit", i64::from(unit.0));
                d.set("at", point(at));
            }
            Event::Attacked {
                attacker,
                target,
                damage,
                ..
            } => {
                d.set("attacker", i64::from(attacker.0));
                d.set("target", i64::from(target.0));
                d.set("damage", i64::from(damage));
            }
            Event::BaseHit { team, damage } => {
                team_of(team);
                d.set("damage", i64::from(damage));
            }
            Event::Died {
                unit, team, kind, ..
            } => {
                team_of(team);
                d.set("unit", i64::from(unit.0));
                d.set("kind", kind_index(kind));
            }
            Event::Finished { verdict, .. } => d.set("result", verdict.label()),
            Event::Ignored { team, reason } => {
                team_of(team);
                d.set("reason", reason.to_string().as_str());
            }
        }
        d
    }

    fn view(state: &Battlefield) -> VarDictionary {
        Self::view_as(state, None)
    }
}

impl PresentAs for SkirmishView {
    fn view_as(state: &Battlefield, viewer: Option<&Role>) -> VarDictionary {
        let v = view(state, viewer.copied());
        let units: PackedInt32Array = v.units.iter().flat_map(|u| unit_row(u, viewer)).collect();
        let bases: VarArray = v
            .bases
            .iter()
            .map(|b| {
                let mut d = VarDictionary::new();
                d.set("hp", i64::from(b.hp.0));
                // 見えない値は、キーごと渡さない
                if let Some(money) = b.money {
                    d.set("money", i64::from(money));
                }
                if let Some((queue, progress)) = &b.queue {
                    let queue: PackedInt32Array = queue.iter().map(|k| kind_index(*k)).collect();
                    d.set("queue", &queue);
                    d.set("progress", i64::from(*progress));
                }
                d.to_variant()
            })
            .collect();
        let mut d = VarDictionary::new();
        d.set("units", &units);
        d.set("bases", &bases);
        d.set("result", v.verdict.map_or("", |verdict| verdict.label()));
        d
    }
}

/// 小競り合いを動かすノード。
#[derive(GodotClass)]
#[class(base = Node, init)]
struct SkirmishSim {
    host: Host<Rules>,
    /// 見る人(`None` は審判)
    #[init(val = Some(Role::Seat(Team::Red)))]
    viewer: Option<Role>,
    /// 青を動かす相手役
    opponent: Option<Bot>,
    base: Base<Node>,
}

#[godot_api]
impl SkirmishSim {
    /// 見る人に見える出来事。`kind` は種類(`Attacked` など)、`data` はその中身
    #[signal]
    fn rule_event(kind: StringName, data: VarDictionary);

    /// `units` の1体ぶんの整数の数(並びは id・陣営・種類・x・y・体力・命令・行き先の x・y)
    #[constant]
    const UNIT_STRIDE: i32 = UNIT_STRIDE as i32;

    /// コマンドの1行を溜める。次の `step` で当たる。読めなければエラーの文言を返す(成功は空)
    #[func]
    fn submit(&mut self, line: GString) -> GString {
        message(self.host.submit(&line.to_string()))
    }

    /// 溜めたコマンドを当てて1ティック進める
    #[func]
    fn step(&mut self) {
        if let Some(bot) = &mut self.opponent {
            let mut ready = self.host.tick().is_multiple_of(BOT_THINK);
            while let Some(command) = bot.decide(ready, self.host.state()) {
                ready = false;
                self.host.push(command);
            }
        }
        for event in self.host.step() {
            if let Some(seen) = Rules::event_as(&event, self.viewer.as_ref()) {
                let (kind, data) = (SkirmishView::kind(&seen), SkirmishView::event(&seen));
                self.signals().rule_event().emit(&kind, &data);
            }
        }
    }

    /// 対戦を最初から始める。`opponent` が真なら、青を相手役が動かす
    #[func]
    fn reset(&mut self, opponent: bool) {
        self.host = Host::default();
        self.opponent = opponent.then(|| Bot::new(Team::Blue, Strategy::Counter));
    }

    /// 台本を最初から再生する。見る人は台本の `#!as`(なければ審判)。読めなければエラーの文言を返す(成功は空)
    #[func]
    fn play(&mut self, source: GString) -> GString {
        let source = source.to_string();
        let header = match scenario::header(&source) {
            Ok(header) => header,
            Err(e) => return GString::from(e.to_string().as_str()),
        };
        let viewer = header.role.map_or(REFEREE.into(), |(_, name)| name);
        let error = self.set_viewer(GString::from(viewer.as_str()));
        if !error.is_empty() {
            return error;
        }
        self.reset(false);
        message(self.host.play(&source))
    }

    /// 台本のコマンドが残っているか
    #[func]
    fn playing(&self) -> bool {
        self.host.playing()
    }

    /// 進めたティックの数
    #[func]
    fn tick(&self) -> i64 {
        self.host.tick() as i64
    }

    /// 見る人を変える(`red` / `blue` / `spectator` / `referee`)。その名前がなければエラーの文言を返す(成功は空)
    #[func]
    fn set_viewer(&mut self, name: GString) -> GString {
        let name = name.to_string();
        if name == REFEREE {
            self.viewer = None;
            return GString::new();
        }
        let role = Role::from_str(&name);
        if let Ok(role) = role {
            self.viewer = Some(role);
        }
        message(role)
    }

    /// 見る人の名前
    #[func]
    fn viewer(&self) -> GString {
        let name = self.viewer.map_or(REFEREE.into(), |r| r.to_string());
        GString::from(name.as_str())
    }

    /// 見る人に見える状態
    #[func]
    fn view(&self) -> VarDictionary {
        SkirmishView::view_as(self.host.state(), self.viewer.as_ref())
    }

    /// 霧の画像(`Image.FORMAT_LA8`。大きさは `field().fog`)。見えないマスだけ不透明。霧のない人には空
    #[func]
    fn fog(&self) -> PackedByteArray {
        let Some(Role::Seat(team)) = self.viewer else {
            return PackedByteArray::new();
        };
        let state = self.host.state();
        let center = |cell: i32| cell * FOG_CELL + FOG_CELL / 2;
        (0..FIELD_H / FOG_CELL)
            .flat_map(|y| (0..FIELD_W / FOG_CELL).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                let at = Pos {
                    x: center(x),
                    y: center(y),
                };
                [255, if state.sees(team, at) { 0 } else { 255 }]
            })
            .collect()
    }

    /// 状態のハッシュ(Rust だけで動かしたときと一致するかの確認用)
    #[func]
    fn state_hash(&self) -> GString {
        GString::from(format!("{:016x}", state_hash(self.host.state())).as_str())
    }

    /// 変わらない定義(戦場・霧のマスの数・拠点・種類)。陣営と種類は番号で引く
    #[func]
    fn field() -> VarDictionary {
        let bases: PackedVector2Array = Team::ALL
            .iter()
            .map(|t| point(t.base_pos()).to_vector2())
            .collect();
        let kinds: VarArray = Kind::ALL
            .iter()
            .map(|kind| {
                let def = kind.def();
                let mut d = VarDictionary::new();
                d.set("name", kind.to_string().as_str());
                d.set("hp", i64::from(def.hp.0));
                d.set("cost", i64::from(def.cost));
                d.set("build", i64::from(def.build));
                d.to_variant()
            })
            .collect();
        let teams: PackedStringArray = Team::ALL
            .iter()
            .map(|t| GString::from(t.to_string().as_str()))
            .collect();
        let mut d = VarDictionary::new();
        d.set("size", Vector2i::new(FIELD_W, FIELD_H));
        d.set("fog", Vector2i::new(FIELD_W / FOG_CELL, FIELD_H / FOG_CELL));
        d.set("teams", &teams);
        d.set("bases", &bases);
        d.set("base_radius", BASE_RADIUS);
        d.set("base_hp", i64::from(BASE_HP.0));
        d.set("kinds", &kinds);
        d
    }
}
