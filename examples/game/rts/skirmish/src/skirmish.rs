//! 小競り合い(小さな RTS)。仕様は `SPEC.md`。
//!
//! - 1ステップ = 1ティック(実時間の 1/30 秒を想定。実時間との対応は画面の側の仕事で、ルールは知らない)
//! - 座標は整数。乱数は使わない(同じ入力なら必ず同じ結果)
//! - 集約は戦場全体(`Battlefield`)。ユニットどうしの相互作用(索敵・攻撃)を純粋関数のまま書く
//! - 移動と戦闘は「同時解決」: そのルールの初めの配置で全員の判断を決めてから、まとめて適用する
//! - コマンドは命令と生産の列だけを変える。位置・体力・収入はステップでだけ変わる
//! - 霧: 相手のユニットは、自分のユニットか拠点の視界の中だけ見える。見えている陣営はルールが計算して
//!   イベントに持たせる(`Sight`。`Visibility::event_scope` は状態を受け取らないため)

use std::fmt;

use crate::Hp;

mod kind;
mod view;
mod wire;
pub use kind::{Kind, KindDef, MAX_SIGHT};
pub use view::{view, BaseView, Role, View};
pub use wire::BattlefieldDelta;

/// 戦場の幅。座標は 0..=FIELD_W。
pub const FIELD_W: i32 = 960;
/// 戦場の高さ。座標は 0..=FIELD_H。
pub const FIELD_H: i32 = 640;
/// 拠点の最大の体力。
pub const BASE_HP: Hp = Hp(400);
/// 拠点の視界。
pub const BASE_SIGHT: i32 = 180;
/// 拠点の大きさ(攻撃が届く距離に足す半径)。
pub const BASE_RADIUS: i32 = 24;
/// 収入: このティック数ごとにお金が 1 増える。
pub const INCOME_EVERY: u32 = 3;
/// 初めのお金。
pub const START_MONEY: u32 = 150;
/// 生産の列の長さの上限。
pub const QUEUE_MAX: usize = 5;
/// 陣営ごとのユニットの上限(生産の列を含めて数える)。
pub const UNIT_CAP: usize = 40;
/// 時間切れのティック(5 分)。
pub const TIME_LIMIT: u32 = 9_000;

/// ユニットの識別子。生成順に 1, 2, 3 … と振る(再利用しない)。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, omochabox::Arg)]
#[arg(prefix = "u", what = "ユニット")]
pub struct UnitId(pub u32);

/// 陣営(席を兼ねる)。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, omochabox::Arg)]
#[arg(what = "陣営")]
pub enum Team {
    #[arg(alias = "赤")]
    Red,
    #[arg(alias = "青")]
    Blue,
}

impl Team {
    /// red, blue の順。
    pub const ALL: [Team; 2] = [Team::Red, Team::Blue];

    /// 配列の添え字(red = 0, blue = 1)。
    pub fn index(self) -> usize {
        match self {
            Team::Red => 0,
            Team::Blue => 1,
        }
    }

    /// 相手の陣営。
    pub fn other(self) -> Team {
        match self {
            Team::Red => Team::Blue,
            Team::Blue => Team::Red,
        }
    }

    /// 拠点の位置。
    pub fn base_pos(self) -> Pos {
        match self {
            Team::Red => Pos { x: 80, y: 320 },
            Team::Blue => Pos { x: 880, y: 320 },
        }
    }

    /// 作ったユニットが現れる位置(拠点から中央へ 40)。
    pub fn rally(self) -> Pos {
        match self {
            Team::Red => Pos { x: 120, y: 320 },
            Team::Blue => Pos { x: 840, y: 320 },
        }
    }
}

/// 戦場上の位置(整数座標)。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    /// 戦場の範囲に収めた位置。
    pub fn clamped(x: i32, y: i32) -> Pos {
        Pos {
            x: x.clamp(0, FIELD_W),
            y: y.clamp(0, FIELD_H),
        }
    }

    /// 距離の2乗(平方根を使わず、整数のまま比べる)。
    pub fn dist2(self, other: Pos) -> i64 {
        let dx = i64::from(self.x - other.x);
        let dy = i64::from(self.y - other.y);
        dx * dx + dy * dy
    }

    /// `other` が距離 `r` 以内か。
    pub fn within(self, other: Pos, r: i32) -> bool {
        self.dist2(other) <= i64::from(r) * i64::from(r)
    }

    /// 目標へ1ティック分(各軸 `speed` まで)近づいた位置。
    pub fn stepped_toward(self, target: Pos, speed: i32) -> Pos {
        Pos {
            x: self.x + (target.x - self.x).clamp(-speed, speed),
            y: self.y + (target.y - self.y).clamp(-speed, speed),
        }
    }

    /// 点対称に映した位置(公平さのテスト用)。
    pub fn mirrored(self) -> Pos {
        Pos {
            x: FIELD_W - self.x,
            y: FIELD_H - self.y,
        }
    }
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({},{})", self.x, self.y)
    }
}

/// ユニットに与えられている命令。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    /// その場にいる(視界内の相手を追い、射程内なら攻撃する)
    Idle,
    /// 目的地へ進む。射程内に相手がいるあいだは止まって戦うが、視界内の相手を追いはしない
    MoveTo(Pos),
    /// 目的地へ進みつつ、視界内の相手を追う。相手がいなければ、見えている相手の拠点か目的地へ
    AttackMove(Pos),
}

/// ユニット。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Unit {
    pub id: UnitId,
    pub team: Team,
    pub kind: Kind,
    pub pos: Pos,
    pub hp: Hp,
    pub order: Order,
    /// 次に攻撃できるまでの残りティック(0 なら攻撃できる)
    pub cooldown: u8,
    /// 索敵で追っている相手
    pub chasing: Option<UnitId>,
}

/// 拠点。位置は陣営で決まる(`Team::base_pos`)。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Base {
    /// 体力。0 で負け
    pub hp: Hp,
    /// お金
    pub money: u32,
    /// 生産の列(先頭だけが進む)
    pub queue: Vec<Kind>,
    /// 先頭の生産の進み具合(ティック)
    pub progress: u32,
}

impl Default for Base {
    fn default() -> Self {
        Base {
            hp: BASE_HP,
            money: START_MONEY,
            queue: Vec::new(),
            progress: 0,
        }
    }
}

/// 決着。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    RedWin,
    BlueWin,
    Draw,
}

impl Verdict {
    /// 結果のラベル(`Status::Finished::result`)。
    pub fn label(self) -> &'static str {
        match self {
            Verdict::RedWin => "red_win",
            Verdict::BlueWin => "blue_win",
            Verdict::Draw => "draw",
        }
    }
}

/// 出来事を見られる陣営の集合(R-070)。観戦者と審判は常に見る。
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Sight(u8);

impl Sight {
    /// `team` を加えた集合。
    pub fn with(self, team: Team) -> Sight {
        Sight(self.0 | 1 << team.index())
    }

    /// `team` が見ているか。
    pub fn has(self, team: Team) -> bool {
        self.0 & 1 << team.index() != 0
    }

    /// 2つの集合を合わせる。
    pub fn union(self, other: Sight) -> Sight {
        Sight(self.0 | other.0)
    }

    /// 見ている陣営(red, blue の順)。
    pub fn teams(self) -> impl Iterator<Item = Team> {
        Team::ALL.into_iter().filter(move |t| self.has(*t))
    }
}

impl fmt::Debug for Sight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.teams()).finish()
    }
}

/// 攻撃先。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Unit(UnitId),
    Base(Team),
}

/// 戦場全体(この題材の集約)。
///
/// 不変条件は SPEC 11 章(`check` は `tests/common`)。`Default` が対戦の始まり。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Battlefield {
    tick: u32,
    bases: [Base; 2],
    /// id の昇順
    units: Vec<Unit>,
    next_id: u32,
    verdict: Option<Verdict>,
}

impl Battlefield {
    /// ティック。
    pub fn tick(&self) -> u32 {
        self.tick
    }

    /// 拠点。
    pub fn base(&self, team: Team) -> &Base {
        &self.bases[team.index()]
    }

    /// ユニット(id の昇順)。
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    /// 最後に振った id。
    pub fn next_id(&self) -> u32 {
        self.next_id
    }

    /// 決着(まだなら `None`)。
    pub fn verdict(&self) -> Option<Verdict> {
        self.verdict
    }

    pub fn unit(&self, id: UnitId) -> Option<&Unit> {
        self.units
            .binary_search_by_key(&id, |u| u.id)
            .ok()
            .map(|i| &self.units[i])
    }

    fn unit_mut(&mut self, id: UnitId) -> Option<&mut Unit> {
        self.units
            .binary_search_by_key(&id, |u| u.id)
            .ok()
            .map(|i| &mut self.units[i])
    }

    /// 陣営のユニットの数と生産の列の長さの和(上限 `UNIT_CAP` と比べる数)。
    pub fn headcount(&self, team: Team) -> usize {
        self.units.iter().filter(|u| u.team == team).count() + self.base(team).queue.len()
    }

    /// R-070: `team` に `pos` が見えるか(自分の拠点か、自分のユニットの視界の中)。
    pub fn sees(&self, team: Team, pos: Pos) -> bool {
        team.base_pos().within(pos, BASE_SIGHT)
            || self
                .units
                .iter()
                .any(|u| u.team == team && u.pos.within(pos, u.kind.def().sight))
    }

    /// R-070: `owner` の陣営のものが `pos` にあるとき、それを見られる陣営。
    pub fn seen_at(&self, pos: Pos, owner: Team) -> Sight {
        let other = owner.other();
        let sight = Sight::default().with(owner);
        if self.sees(other, pos) {
            sight.with(other)
        } else {
            sight
        }
    }

    /// 生き残っている陣営の拠点の体力。
    fn base_hp(&self, team: Team) -> Hp {
        self.base(team).hp
    }

    /// 決着したときの属性(拠点の体力・ティック)をつけた進行の状態。
    fn status(&self) -> omochabox::Status {
        let Some(verdict) = self.verdict else {
            return omochabox::Status::Running;
        };
        let ranking: Vec<Vec<&str>> = match verdict {
            Verdict::RedWin => vec![vec!["red"], vec!["blue"]],
            Verdict::BlueWin => vec![vec!["blue"], vec!["red"]],
            Verdict::Draw => vec![vec!["red", "blue"]],
        };
        omochabox::Status::finished(verdict.label())
            .attr("red", i64::from(self.base_hp(Team::Red).0))
            .attr("blue", i64::from(self.base_hp(Team::Blue).0))
            .attr("tick", i64::from(self.tick))
            .ranked(ranking)
    }
}

/// 近傍探索用の一様格子。1ルールの判断のたびに作り直す一時データで、状態には持たない
/// (状態に持つと、ユニットが動くたびに更新が要り、不変条件が増えるため)。
///
/// 1マスの大きさは `MAX_SIGHT`。視界・射程はそれ以下なので、自分のマスと周囲8マスだけ見れば足りる。
/// マス内は `units` の並び(id の昇順)のままなので、結果は全員を調べたときと必ず同じになる。
struct Grid {
    cells: Buckets,
}

/// 一様格子のマス(各マスはユニットの添字の列)。
type Buckets = omochabox_kit::Grid<
    Vec<usize>,
    { (FIELD_W / MAX_SIGHT) as usize + 1 },
    { (FIELD_H / MAX_SIGHT) as usize + 1 },
>;

impl Grid {
    fn cell_of(pos: Pos) -> (i32, i32) {
        let x = (pos.x.max(0) / MAX_SIGHT).min(Buckets::WIDTH as i32 - 1);
        let y = (pos.y.max(0) / MAX_SIGHT).min(Buckets::HEIGHT as i32 - 1);
        (x, y)
    }

    fn build(units: &[Unit]) -> Grid {
        let mut cells = Buckets::default();
        for (index, unit) in units.iter().enumerate() {
            cells[Grid::cell_of(unit.pos)].push(index);
        }
        Grid { cells }
    }

    /// `unit` から距離 `radius` 以内で最も近い相手のユニット(同じ距離なら id が小さいほう)。
    fn nearest_enemy(&self, units: &[Unit], unit: &Unit, radius: i32) -> Option<UnitId> {
        let c = Grid::cell_of(unit.pos);
        let mut best: Option<(i64, UnitId)> = None;
        // 自分のマスと周囲8マス(盤の外は除く)。最小を取るので順によらない
        for cell in std::iter::once(c).chain(Buckets::around(c, 1)) {
            for &index in &self.cells[cell] {
                let other = &units[index];
                if other.team == unit.team || !unit.pos.within(other.pos, radius) {
                    continue;
                }
                let key = (unit.pos.dist2(other.pos), other.id);
                if best.is_none_or(|b| key < b) {
                    best = Some(key);
                }
            }
        }
        best.map(|(_, id)| id)
    }

    /// R-051: 射程内で最も近い相手のユニット。いなければ、射程内の相手の拠点。
    fn target_of(&self, units: &[Unit], unit: &Unit) -> Option<Target> {
        let range = unit.kind.def().range;
        self.nearest_enemy(units, unit, range)
            .map(Target::Unit)
            .or_else(|| {
                let enemy = unit.team.other();
                unit.pos
                    .within(enemy.base_pos(), range + BASE_RADIUS)
                    .then_some(Target::Base(enemy))
            })
    }

    /// 索敵(ドメインサービス): 視界内で最も近い相手のユニット。
    fn spotted_enemy(&self, units: &[Unit], unit: &Unit) -> Option<UnitId> {
        self.nearest_enemy(units, unit, unit.kind.def().sight)
    }
}

impl Battlefield {
    /// `unit` の攻撃先(R-051)。複数のユニットにまたがる判断なので、戦場が答える。
    pub fn target_of(&self, unit: &Unit) -> Option<Target> {
        Grid::build(&self.units).target_of(&self.units, unit)
    }

    /// 索敵(ドメインサービス): `unit` の視界内で最も近い相手のユニット。
    pub fn spotted_enemy(&self, unit: &Unit) -> Option<UnitId> {
        Grid::build(&self.units).spotted_enemy(&self.units, unit)
    }
}

/// 無効な操作の理由。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "無視の理由")]
pub enum Ignore {
    /// お金が足りない
    NoMoney,
    /// 生産の列がいっぱい
    QueueFull,
    /// ユニットの上限(列を含む)
    UnitCap,
    /// そのユニットはいない(倒れた後の指示など)
    UnknownUnit,
    /// 相手のユニットに指示した
    NotYours,
    /// 決着の後
    Finished,
}

/// ルールが返す出来事。`seen` は見られる陣営(R-070)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 生産を頼んだ
    Queued { team: Team, kind: Kind },
    /// 移動の命令を受けた
    MoveOrdered { team: Team, unit: UnitId, to: Pos },
    /// 進撃の命令を受けた
    AttackOrdered { team: Team, unit: UnitId, to: Pos },
    /// 停止の命令を受けた
    Stopped { team: Team, unit: UnitId },
    /// 生産を終え、集合地点に現れた
    Trained {
        unit: UnitId,
        team: Team,
        kind: Kind,
        at: Pos,
        seen: Sight,
    },
    /// 視界内に相手を見つけ、追い始めた(追う相手が変わったときだけ)
    Spotted {
        unit: UnitId,
        enemy: UnitId,
        seen: Sight,
    },
    /// 目的地に着いた
    Arrived { team: Team, unit: UnitId, at: Pos },
    /// ユニットを攻撃した
    Attacked {
        attacker: UnitId,
        target: UnitId,
        damage: u32,
        seen: Sight,
    },
    /// 拠点が攻撃を受けた(そのティックの合計)
    BaseHit { team: Team, damage: u32 },
    /// 倒れた(戦場から取り除いた)
    Died {
        unit: UnitId,
        team: Team,
        kind: Kind,
        seen: Sight,
    },
    /// 決着した
    Finished { verdict: Verdict, red: Hp, blue: Hp },
    /// 仕込みでユニットを出した
    Spawned {
        unit: UnitId,
        team: Team,
        kind: Kind,
        at: Pos,
    },
    /// 無効な操作だった
    Ignored { team: Team, reason: Ignore },
}

/// ルール判断の結果。
pub type Outcome = omochabox::Outcome<Battlefield, Event>;

fn ignored(state: Battlefield, team: Team, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { team, reason })
}

/// 指示の検査: 決着していない・ユニットがいる・自分のもの。ルールと遊び手が同じ関数を使う。
pub fn can_order(state: &Battlefield, team: Team, unit: UnitId) -> Result<(), Ignore> {
    if state.verdict.is_some() {
        return Err(Ignore::Finished);
    }
    match state.unit(unit) {
        None => Err(Ignore::UnknownUnit),
        Some(u) if u.team != team => Err(Ignore::NotYours),
        Some(_) => Ok(()),
    }
}

/// 生産の検査(R-010)。ルールと遊び手が同じ関数を使う。
pub fn can_train(state: &Battlefield, team: Team, kind: Kind) -> Result<(), Ignore> {
    let base = state.base(team);
    if state.verdict.is_some() {
        Err(Ignore::Finished)
    } else if base.money < kind.def().cost {
        Err(Ignore::NoMoney)
    } else if base.queue.len() >= QUEUE_MAX {
        Err(Ignore::QueueFull)
    } else if state.headcount(team) >= UNIT_CAP {
        Err(Ignore::UnitCap)
    } else {
        Ok(())
    }
}

/// 命令を書き換える(R-011〜R-013 の共通部分)。
fn give_order(state: Battlefield, team: Team, unit: UnitId, order: Order, event: Event) -> Outcome {
    if let Err(reason) = can_order(&state, team, unit) {
        return ignored(state, team, reason);
    }
    let mut next = state;
    if let Some(u) = next.unit_mut(unit) {
        u.order = order;
    }
    Outcome::only_event(next, event)
}

/// 小競り合いのルール宣言。
#[omochabox::rules]
pub mod rules {
    use super::*;

    /// R-010 生産を頼む。費用はこのときに払う。
    #[rule(command)]
    pub fn train(state: Battlefield, team: Team, kind: Kind) -> Outcome {
        if let Err(reason) = can_train(&state, team, kind) {
            return ignored(state, team, reason);
        }
        let mut next = state;
        let base = &mut next.bases[team.index()];
        base.money -= kind.def().cost;
        base.queue.push(kind);
        Outcome::only_event(next, Event::Queued { team, kind })
    }

    /// R-011 目的地へ移動させる(追わない)。
    #[rule(command, name = "move")]
    pub fn move_to(state: Battlefield, team: Team, unit: UnitId, x: i32, y: i32) -> Outcome {
        let to = Pos::clamped(x, y);
        give_order(
            state,
            team,
            unit,
            Order::MoveTo(to),
            Event::MoveOrdered { team, unit, to },
        )
    }

    /// R-012 目的地へ進撃させる(視界内の相手を追い、見えている拠点へ向かう)。
    #[rule(command)]
    pub fn attack(state: Battlefield, team: Team, unit: UnitId, x: i32, y: i32) -> Outcome {
        let to = Pos::clamped(x, y);
        give_order(
            state,
            team,
            unit,
            Order::AttackMove(to),
            Event::AttackOrdered { team, unit, to },
        )
    }

    /// R-013 その場に止まらせる。
    #[rule(command)]
    pub fn stop(state: Battlefield, team: Team, unit: UnitId) -> Outcome {
        give_order(
            state,
            team,
            unit,
            Order::Idle,
            Event::Stopped { team, unit },
        )
    }

    /// R-090 仕込み: 指定の位置にユニットを出す(お金・列によらない。上限は守る)。
    #[rule(command, staging)]
    pub fn spawn(state: Battlefield, team: Team, kind: Kind, x: i32, y: i32) -> Outcome {
        if state.headcount(team) >= UNIT_CAP {
            return ignored(state, team, Ignore::UnitCap);
        }
        let at = Pos::clamped(x, y);
        let mut next = state;
        let unit = next.add_unit(team, kind, at);
        Outcome::only_event(
            next,
            Event::Spawned {
                unit,
                team,
                kind,
                at,
            },
        )
    }

    /// 決着の後は、ステップのルールを動かさない。
    #[rule(step_when)]
    pub fn playing(state: &Battlefield) -> bool {
        state.verdict.is_none()
    }

    /// R-020 時間: ティック・収入・攻撃の待ち。
    #[rule(on_step, order = 0)]
    pub fn time(state: Battlefield) -> Outcome {
        let mut next = state;
        next.tick += 1;
        if next.tick.is_multiple_of(INCOME_EVERY) {
            for base in &mut next.bases {
                base.money += 1;
            }
        }
        for unit in &mut next.units {
            unit.cooldown = unit.cooldown.saturating_sub(1);
        }
        Outcome::unchanged(next)
    }

    /// R-030 生産: 列の先頭が進み、できたら集合地点に現れる。
    #[rule(on_step, order = 10)]
    pub fn produce(state: Battlefield) -> Outcome {
        let mut done = Vec::new();
        let mut next = state.clone();
        for team in Team::ALL {
            let base = &mut next.bases[team.index()];
            let Some(&kind) = base.queue.first() else {
                continue;
            };
            base.progress += 1;
            if base.progress >= kind.def().build {
                base.queue.remove(0);
                base.progress = 0;
                done.push((team, kind));
            }
        }
        let mut events = Vec::new();
        for (team, kind) in done {
            let at = team.rally();
            let unit = next.add_unit(team, kind, at);
            events.push(Event::Trained {
                unit,
                team,
                kind,
                at,
                seen: state.seen_at(at, team),
            });
        }
        Outcome {
            state: next,
            events,
        }
    }

    /// R-040 移動(同時解決)。判断はこのルールの初めの配置で行う。
    #[rule(on_step, order = 20)]
    pub fn advance(state: Battlefield) -> Outcome {
        enum Plan {
            Hold,
            Chase(UnitId, Pos),
            Toward(Pos),
            Goal(Pos),
        }
        let grid = Grid::build(&state.units);
        let plans: Vec<Plan> = state
            .units
            .iter()
            .map(|u| {
                if grid.target_of(&state.units, u).is_some() {
                    return Plan::Hold;
                }
                let hunts = matches!(u.order, Order::Idle | Order::AttackMove(_));
                if let Some(enemy) = grid.spotted_enemy(&state.units, u).filter(|_| hunts) {
                    let at = state.unit(enemy).map_or(u.pos, |e| e.pos);
                    return Plan::Chase(enemy, at);
                }
                match u.order {
                    Order::AttackMove(goal) => {
                        let base = u.team.other().base_pos();
                        if u.pos.within(base, u.kind.def().sight + BASE_RADIUS) {
                            Plan::Toward(base)
                        } else {
                            Plan::Goal(goal)
                        }
                    }
                    Order::MoveTo(goal) => Plan::Goal(goal),
                    Order::Idle => Plan::Hold,
                }
            })
            .collect();

        let mut events = Vec::new();
        let mut next = state.clone();
        for (unit, plan) in next.units.iter_mut().zip(plans) {
            let speed = unit.kind.def().speed;
            match plan {
                Plan::Hold => {}
                Plan::Chase(enemy, at) => {
                    if unit.chasing != Some(enemy) {
                        unit.chasing = Some(enemy);
                        events.push(Event::Spotted {
                            unit: unit.id,
                            enemy,
                            seen: state.seen_at(unit.pos, unit.team),
                        });
                    }
                    unit.pos = unit.pos.stepped_toward(at, speed);
                }
                Plan::Toward(at) => {
                    unit.chasing = None;
                    unit.pos = unit.pos.stepped_toward(at, speed);
                }
                Plan::Goal(goal) => {
                    unit.chasing = None;
                    unit.pos = unit.pos.stepped_toward(goal, speed);
                    if unit.pos == goal {
                        unit.order = Order::Idle;
                        events.push(Event::Arrived {
                            team: unit.team,
                            unit: unit.id,
                            at: goal,
                        });
                    }
                }
            }
        }
        Outcome {
            state: next,
            events,
        }
    }

    /// R-050 戦闘(同時解決)。全員の攻撃先を決めてからまとめて当てる。
    /// 同じティックに倒れたユニットの攻撃も有効。
    #[rule(on_step, order = 30)]
    pub fn fight(state: Battlefield) -> Outcome {
        // 決める: このルールの初めの配置で、全員の攻撃先
        let grid = Grid::build(&state.units);
        let attacks: Vec<(Unit, Target)> = state
            .units
            .iter()
            .filter(|u| u.cooldown == 0)
            .filter_map(|u| grid.target_of(&state.units, u).map(|t| (*u, t)))
            .collect();

        // 当てる
        let mut next = state.clone();
        let mut events = Vec::new();
        let mut base_damage = [0u32; 2];
        for (attacker, target) in attacks {
            match target {
                Target::Unit(id) => {
                    let Some(t) = state.unit(id) else { continue };
                    let damage = attacker.kind.damage_to(t.kind);
                    if let Some(t) = next.unit_mut(id) {
                        t.hp = t.hp.damaged(damage);
                    }
                    events.push(Event::Attacked {
                        attacker: attacker.id,
                        target: id,
                        damage,
                        seen: state
                            .seen_at(attacker.pos, attacker.team)
                            .union(state.seen_at(t.pos, t.team)),
                    });
                }
                Target::Base(team) => {
                    base_damage[team.index()] += attacker.kind.def().attack;
                }
            }
            if let Some(a) = next.unit_mut(attacker.id) {
                a.cooldown = attacker.kind.def().cooldown;
            }
        }
        for team in Team::ALL {
            let damage = base_damage[team.index()];
            if damage > 0 {
                let base = &mut next.bases[team.index()];
                base.hp = base.hp.damaged(damage);
                events.push(Event::BaseHit { team, damage });
            }
        }
        next.units.retain(|u| {
            if u.hp.is_zero() {
                events.push(Event::Died {
                    unit: u.id,
                    team: u.team,
                    kind: u.kind,
                    seen: state.seen_at(u.pos, u.team),
                });
            }
            !u.hp.is_zero()
        });
        Outcome {
            state: next,
            events,
        }
    }

    /// R-060 決着: 拠点が壊れたか、時間切れ。
    #[rule(on_step, order = 40)]
    pub fn judge(state: Battlefield) -> Outcome {
        let red = state.base_hp(Team::Red);
        let blue = state.base_hp(Team::Blue);
        let verdict = match (red.is_zero(), blue.is_zero()) {
            (true, true) => Some(Verdict::Draw),
            (false, true) => Some(Verdict::RedWin),
            (true, false) => Some(Verdict::BlueWin),
            (false, false) if state.tick >= TIME_LIMIT => Some(match red.cmp(&blue) {
                std::cmp::Ordering::Greater => Verdict::RedWin,
                std::cmp::Ordering::Less => Verdict::BlueWin,
                std::cmp::Ordering::Equal => Verdict::Draw,
            }),
            (false, false) => None,
        };
        let Some(verdict) = verdict else {
            return Outcome::unchanged(state);
        };
        let mut next = state;
        next.verdict = Some(verdict);
        Outcome::only_event(next, Event::Finished { verdict, red, blue })
    }

    /// 進行の状態: 誰も待たない。決着したら結果・拠点の体力・ティック・順位。
    #[rule(status)]
    pub fn status(state: &Battlefield) -> omochabox::Status {
        state.status()
    }
}

impl Battlefield {
    /// 新しいユニットを置く(id は生成順)。
    fn add_unit(&mut self, team: Team, kind: Kind, at: Pos) -> UnitId {
        self.next_id += 1;
        let id = UnitId(self.next_id);
        self.units.push(Unit {
            id,
            team,
            kind,
            pos: at,
            hp: kind.def().hp,
            order: Order::Idle,
            cooldown: 0,
            chasing: None,
        });
        id
    }
}

/// 見え方(霧)。観戦者は全部見る(U-02)。陣営は、自分の出来事と、`seen` に自分が入る出来事を見る。
impl omochabox::Visibility for rules::Rules {
    type Role = Role;

    fn roles(_: &Battlefield) -> Vec<Role> {
        vec![
            Role::Spectator,
            Role::Seat(Team::Red),
            Role::Seat(Team::Blue),
        ]
    }

    fn event_scope(event: &Event) -> omochabox::Scope<Role, Event> {
        use omochabox::Scope;
        let team_only = |team: Team| Scope::Only(vec![Role::Spectator, Role::Seat(team)]);
        let seen_by = |seen: Sight| {
            Scope::Only(
                std::iter::once(Role::Spectator)
                    .chain(seen.teams().map(Role::Seat))
                    .collect(),
            )
        };
        match *event {
            Event::Queued { team, .. }
            | Event::MoveOrdered { team, .. }
            | Event::AttackOrdered { team, .. }
            | Event::Stopped { team, .. }
            | Event::Arrived { team, .. }
            | Event::Ignored { team, .. } => team_only(team),
            Event::Trained { seen, .. }
            | Event::Spotted { seen, .. }
            | Event::Attacked { seen, .. }
            | Event::Died { seen, .. } => seen_by(seen),
            Event::BaseHit { .. } | Event::Finished { .. } => Scope::All,
            // 仕込みから出た出来事は審判だけ(フレームワークの既定)
            Event::Spawned { .. } => Scope::Only(Vec::new()),
        }
    }

    fn command_scope(command: &rules::Command) -> omochabox::Scope<Role, rules::Command> {
        use rules::Command::*;
        match *command {
            Train { team, .. } | Move { team, .. } | Attack { team, .. } | Stop { team, .. } => {
                omochabox::Scope::Only(vec![Role::Spectator, Role::Seat(team)])
            }
            Spawn { .. } => omochabox::Scope::Only(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::rules::*;
    use super::*;
    use omochabox::RuleSet;

    fn field(cmds: &[Command]) -> Battlefield {
        cmds.iter().fold(Battlefield::default(), |s, c| {
            Rules::handle(s, c.clone()).state
        })
    }

    fn spawn_at(team: Team, kind: Kind, x: i32, y: i32) -> Command {
        Command::Spawn { team, kind, x, y }
    }

    fn ticks(mut f: Battlefield, n: usize) -> (Battlefield, Vec<Event>) {
        let mut events = Vec::new();
        for _ in 0..n {
            f = Rules::step(f).collect_into(&mut events);
        }
        (f, events)
    }

    #[test]
    fn 格子による近傍探索は全員を調べる探索と同じ結果になる() {
        let mut cmds = Vec::new();
        for i in 0..30 {
            let team = if i % 2 == 0 { Team::Red } else { Team::Blue };
            let kind = [Kind::Infantry, Kind::Archer, Kind::Cavalry][i % 3];
            cmds.push(spawn_at(
                team,
                kind,
                (i as i32 * 37) % 960,
                (i as i32 * 53) % 640,
            ));
        }
        let f = field(&cmds);
        let grid = Grid::build(&f.units);
        for u in &f.units {
            for r in [16, 110, 140, 160] {
                let brute = f
                    .units
                    .iter()
                    .filter(|o| o.team != u.team && u.pos.within(o.pos, r))
                    .min_by_key(|o| (u.pos.dist2(o.pos), o.id))
                    .map(|o| o.id);
                assert_eq!(grid.nearest_enemy(&f.units, u, r), brute);
            }
        }
    }

    #[test]
    fn 相性の良い相手にはダメージが2倍() {
        assert_eq!(Kind::Infantry.damage_to(Kind::Cavalry), 16);
        assert_eq!(Kind::Cavalry.damage_to(Kind::Archer), 20);
        assert_eq!(Kind::Archer.damage_to(Kind::Infantry), 16);
        assert_eq!(Kind::Infantry.damage_to(Kind::Archer), 8);
    }

    #[test]
    fn 生産は費用を払って列に入り_生産時間の後に集合地点に現れる() {
        let f = Rules::handle(
            Battlefield::default(),
            Command::Train {
                team: Team::Red,
                kind: Kind::Infantry,
            },
        )
        .state;
        assert_eq!(f.base(Team::Red).money, START_MONEY - 50);
        let (f, events) = ticks(f, 89);
        assert!(f.units.is_empty(), "{events:?}");
        let (f, events) = ticks(f, 1);
        assert_eq!(f.units.len(), 1);
        assert_eq!(f.units[0].pos, Team::Red.rally());
        assert!(matches!(events[0], Event::Trained { .. }));
    }

    #[test]
    fn 相手のユニットには指示できない() {
        let f = field(&[spawn_at(Team::Blue, Kind::Infantry, 500, 300)]);
        let out = Rules::handle(
            f,
            Command::Stop {
                team: Team::Red,
                unit: UnitId(1),
            },
        );
        assert_eq!(
            out.events,
            vec![Event::Ignored {
                team: Team::Red,
                reason: Ignore::NotYours
            }]
        );
    }

    #[test]
    fn 戦闘は同時解決で_相打ちなら両方倒れる() {
        let mut f = field(&[
            spawn_at(Team::Red, Kind::Infantry, 400, 300),
            spawn_at(Team::Blue, Kind::Infantry, 410, 300),
        ]);
        for u in &mut f.units {
            u.hp = Hp(8);
        }
        let (f, events) = ticks(f, 1);
        assert!(f.units.is_empty());
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::Died { .. }))
                .count(),
            2
        );
    }

    #[test]
    fn 霧の外の相手の出来事はその陣営に見えない() {
        let f = field(&[
            spawn_at(Team::Red, Kind::Archer, 480, 100),
            spawn_at(Team::Blue, Kind::Infantry, 480, 200),
            spawn_at(Team::Blue, Kind::Infantry, 480, 600),
        ]);
        assert!(f.sees(Team::Red, Pos { x: 480, y: 200 }));
        assert!(!f.sees(Team::Red, Pos { x: 480, y: 600 }));
        assert_eq!(
            f.seen_at(Pos { x: 480, y: 600 }, Team::Blue),
            Sight::default().with(Team::Blue)
        );
    }

    #[test]
    fn 移動中のユニットは視界内の相手を追わずに進む() {
        let f = field(&[
            spawn_at(Team::Red, Kind::Infantry, 300, 300),
            spawn_at(Team::Blue, Kind::Infantry, 300, 400),
            Command::Move {
                team: Team::Red,
                unit: UnitId(1),
                x: 400,
                y: 300,
            },
        ]);
        let (f, _) = ticks(f, 5);
        assert_eq!(f.unit(UnitId(1)).unwrap().pos, Pos { x: 315, y: 300 });
    }

    #[test]
    fn 進撃は見えている相手の拠点へ向かい_届けば拠点を攻撃する() {
        let f = field(&[
            spawn_at(Team::Red, Kind::Infantry, 760, 320),
            Command::Attack {
                team: Team::Red,
                unit: UnitId(1),
                x: 760,
                y: 320,
            },
        ]);
        let (f, events) = ticks(f, 40);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::BaseHit {
                team: Team::Blue,
                ..
            }
        )));
        assert!(f.base(Team::Blue).hp < BASE_HP);
    }
}
