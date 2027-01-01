//! 戦闘(SPEC 1.3 の「ルール集合を入れ子にする」)。閉じた小さなゲームとして、単独で台本・テスト・計測ができる
//! (CLI の名前は `battle`)。全体の `errand.rs` は戦闘中のコマンドをここへ委譲する。
//!
//! 通常戦とヌシ戦は分けない(SPEC 1.4)。ターンの流れ(`turn`)は1つだけで、敵の違いは
//! 定義の表(`Foe::def`)と、敵の行動を決める関数(`foe_action`)に閉じ込める。

use omochabox::Rng;

use crate::data::{DrinkError, Foe, FoeDef, Hero, ANGER_ATK, CHARGE_EVERY, HERO_DEF, MAX_HP};

/// 戦闘の局面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BattlePhase {
    /// `begin` を待っている(単独で使うときだけ)
    #[default]
    Ready,
    /// 戦っている
    Fighting,
    /// 決着した
    Over(BattleEnd),
}

/// 戦闘の決着。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleEnd {
    /// 勝った(手に入れたお金)
    Won {
        /// お金
        gold: u16,
    },
    /// 逃げた
    Fled,
    /// 負けた
    Lost,
}

impl BattleEnd {
    /// 結果のラベル(`Status`)。
    pub fn label(self) -> &'static str {
        match self {
            BattleEnd::Won { .. } => "won",
            BattleEnd::Fled => "fled",
            BattleEnd::Lost => "lost",
        }
    }
}

/// どちらの攻撃か。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// 勇者
    Hero,
    /// 敵
    Foe,
}

/// 敵の行動(B-014 が決める)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoeAction {
    /// 攻撃
    Attack,
    /// 力をためる(ダメージなし。次は Smash)
    Charge,
    /// ためた2倍の攻撃
    Smash,
}

/// 受け付けなかった理由(SPEC 4.2)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Ignore {
    /// 2回目の `begin`
    AlreadyBegun,
    /// 始まる前か決着の後
    NotFighting,
    /// 薬がない
    NoPotion,
    /// HP が満タン
    FullHp,
    /// 逃げられない敵
    CannotRun,
}

impl From<DrinkError> for Ignore {
    fn from(e: DrinkError) -> Self {
        match e {
            DrinkError::NoPotion => Ignore::NoPotion,
            DrinkError::FullHp => Ignore::FullHp,
        }
    }
}

/// 戦闘の状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Battle {
    /// 局面
    pub phase: BattlePhase,
    /// 勇者の写し(終わると全体へ戻す)
    pub hero: Hero,
    /// 敵
    pub foe: Foe,
    /// 敵の HP
    pub foe_hp: u16,
    /// 敵が行動した回数
    pub turn: u32,
    /// 力をためた(次の敵の行動が Smash)
    pub charged: bool,
    /// 怒った(攻撃 +3)
    pub angry: bool,
    /// 乱数(全体から預かる)
    pub rng: Rng,
}

impl Default for Battle {
    fn default() -> Self {
        Battle {
            phase: BattlePhase::Ready,
            hero: Hero::default(),
            foe: Foe::Slime,
            foe_hp: 0,
            turn: 0,
            charged: false,
            angry: false,
            rng: Rng::new(0),
        }
    }
}

/// 戦闘の出来事(SPEC 6 章)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// 始まった
    Begun {
        /// 敵
        foe: Foe,
    },
    /// 攻撃が当たった
    Hit {
        /// 攻撃した側
        by: Side,
        /// ダメージ
        damage: u16,
    },
    /// 身を守った
    Defended,
    /// 薬を飲んだ
    Drank {
        /// 戻った後の HP
        hp: u16,
    },
    /// 逃げられなかった
    RunFailed,
    /// 敵が力をためた
    Charged,
    /// 敵が怒った
    Enraged,
    /// 決着した
    Ended {
        /// 決着
        end: BattleEnd,
    },
    /// 受け付けなかった
    Ignored {
        /// 理由
        reason: Ignore,
    },
}

/// 戦闘のルールの戻り値。
pub type Outcome = omochabox::Outcome<Battle, Event>;

impl Battle {
    /// 戦闘を始めた状態(全体の R-030 と、単独の `begin` が使う)。
    pub fn new(hero: Hero, foe: Foe, rng: Rng) -> Self {
        Battle {
            phase: BattlePhase::Fighting,
            hero,
            foe,
            foe_hp: foe.def().hp,
            rng,
            ..Battle::default()
        }
    }

    /// 敵の定義。
    pub fn def(&self) -> FoeDef {
        self.foe.def()
    }

    /// 戦っているか。
    pub fn fighting(&self) -> bool {
        self.phase == BattlePhase::Fighting
    }

    /// 決着(まだなら `None`)。
    pub fn end(&self) -> Option<BattleEnd> {
        match self.phase {
            BattlePhase::Over(end) => Some(end),
            _ => None,
        }
    }

    /// 1ターン(SPEC 5.2): 勇者の行動の後、決着していなければ敵が行動する。
    /// 勇者の行動は `act` に書き、敵の行動・決着の確認はここに1つだけ書く。
    fn turn(mut self, defend: bool, act: impl FnOnce(&mut Self, &mut Vec<Event>)) -> Outcome {
        let mut events = Vec::new();
        act(&mut self, &mut events);
        if self.fighting() {
            self.foe_acts(defend, &mut events);
        }
        Outcome {
            state: self,
            events,
        }
    }

    /// B-010 勇者の攻撃(と B-016 怒る)。
    fn hero_attacks(&mut self, events: &mut Vec<Event>) {
        let def = self.def();
        let damage = self.hero.atk().saturating_sub(def.def).max(1) + self.rng.below(3) as u16;
        self.foe_hp = self.foe_hp.saturating_sub(damage);
        events.push(Event::Hit {
            by: Side::Hero,
            damage,
        });
        if self.foe_hp == 0 {
            return self.finish(BattleEnd::Won { gold: def.gold }, events);
        }
        if def.enrages && !self.angry && self.foe_hp <= def.hp / 2 {
            self.angry = true;
            events.push(Event::Enraged);
        }
    }

    /// B-015 敵の行動。
    fn foe_acts(&mut self, defend: bool, events: &mut Vec<Event>) {
        let action = foe_action(self);
        self.turn += 1;
        let times = match action {
            FoeAction::Charge => {
                self.charged = true;
                events.push(Event::Charged);
                return;
            }
            FoeAction::Attack => 1,
            FoeAction::Smash => {
                self.charged = false;
                2
            }
        };
        // K-02
        let anger = if self.angry { ANGER_ATK } else { 0 };
        let base =
            (self.def().atk + anger).saturating_sub(HERO_DEF).max(1) + self.rng.below(3) as u16;
        let mut damage = base * times;
        if defend {
            damage /= 2;
        }
        self.hero.hp = self.hero.hp.saturating_sub(damage);
        events.push(Event::Hit {
            by: Side::Foe,
            damage,
        });
        if self.hero.hp == 0 {
            self.finish(BattleEnd::Lost, events);
        }
    }

    /// B-020 決着。
    fn finish(&mut self, end: BattleEnd, events: &mut Vec<Event>) {
        self.phase = BattlePhase::Over(end);
        events.push(Event::Ended { end });
    }
}

/// B-014 敵の行動を決める(純粋関数)。通常の敵とヌシの振る舞いの違いはここだけに書く。
pub fn foe_action(b: &Battle) -> FoeAction {
    if b.charged {
        FoeAction::Smash
    } else if b.def().charges && b.turn % CHARGE_EVERY == CHARGE_EVERY - 1 {
        FoeAction::Charge
    } else {
        FoeAction::Attack
    }
}

fn ignored(state: Battle, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { reason })
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// B-001 始める(単独で使うときの局面づくり。全体は `Battle::new` を直接使う)
    #[rule(command, staging)]
    pub fn begin(state: Battle, foe: Foe, hp: u16, potions: u8, sword: bool, seed: u64) -> Outcome {
        if state.phase != BattlePhase::Ready {
            return ignored(state, Ignore::AlreadyBegun);
        }
        let hero = Hero {
            hp: hp.clamp(1, MAX_HP),
            potions: potions.min(crate::data::MAX_POTIONS),
            sword,
            ..Hero::default()
        };
        Outcome::only_event(Battle::new(hero, foe, Rng::new(seed)), Event::Begun { foe })
    }

    /// B-010 攻撃
    #[rule(command)]
    pub fn attack(state: Battle) -> Outcome {
        if !state.fighting() {
            return ignored(state, Ignore::NotFighting);
        }
        state.turn(false, Battle::hero_attacks)
    }

    /// B-011 防御
    #[rule(command)]
    pub fn defend(state: Battle) -> Outcome {
        if !state.fighting() {
            return ignored(state, Ignore::NotFighting);
        }
        state.turn(true, |_, events| events.push(Event::Defended))
    }

    /// B-012 薬
    #[rule(command)]
    pub fn potion(state: Battle) -> Outcome {
        if !state.fighting() {
            return ignored(state, Ignore::NotFighting);
        }
        if let Err(e) = state.hero.can_drink() {
            return ignored(state, e.into());
        }
        state.turn(false, |b, events| {
            let hp = b.hero.drink();
            events.push(Event::Drank { hp });
        })
    }

    /// B-013 逃げる
    #[rule(command)]
    pub fn run(state: Battle) -> Outcome {
        if !state.fighting() {
            return ignored(state, Ignore::NotFighting);
        }
        if !state.def().can_run {
            return ignored(state, Ignore::CannotRun);
        }
        state.turn(false, |b, events| {
            if b.rng.below(2) == 0 {
                b.finish(BattleEnd::Fled, events);
            } else {
                events.push(Event::RunFailed);
            }
        })
    }

    /// 進行の状態(SPEC 9 章)
    #[rule(status)]
    pub fn status(state: &Battle) -> omochabox::Status {
        match state.phase {
            BattlePhase::Ready | BattlePhase::Fighting => omochabox::Status::awaiting(),
            BattlePhase::Over(end) => omochabox::Status::finished(end.label())
                .attr("turns", i64::from(state.turn))
                .attr("hp", i64::from(state.hero.hp)),
        }
    }
}

/// 先読みの遊び手が乱数の未来を見ないようにする。
impl omochabox::Reseed for rules::Rules {
    fn reseed(state: &mut Battle, seed: u64) {
        state.rng = Rng::new(seed);
    }
}
