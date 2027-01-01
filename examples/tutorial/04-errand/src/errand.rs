//! 全体のルール(SPEC 4.1・5 章)。村は局面の列挙としてここに書き、森は `field.rs` の関数を呼び、
//! 戦闘は `battle.rs` のルール集合へ委譲する(SPEC 1.3)。

use omochabox::{Rng, RuleSet};

use crate::battle::{self, Battle, BattleEnd};
use crate::data::{DrinkError, Foe, Hero, Item, INN_PRICE, MAX_HP, MAX_POTIONS};
use crate::field::{self, Dir, Pos, Tile};

/// 局面(シーン)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Phase {
    /// `start` を待っている
    #[default]
    Ready,
    /// 村
    Town,
    /// 森
    Field {
        /// いる位置
        at: Pos,
    },
    /// 戦闘(終わると `at` の森へ戻る)
    Battle {
        /// 戦闘に入った位置
        at: Pos,
        /// 戦闘の状態(入れ子のルール集合)
        battle: Battle,
    },
    /// 決着した
    Finished(End),
}

/// 決着。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// 薬草を渡した
    Clear,
    /// 負けた
    GameOver {
        /// 負けた相手
        foe: Foe,
    },
}

/// 頼まれ事の進み(この順にしか進まない。I-04)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Quest {
    /// まだ頼まれていない
    #[default]
    NotAsked,
    /// 頼まれた
    Asked,
    /// ヌシを倒して薬草を持っている
    HaveHerb,
    /// 薬草を渡した
    Done,
}

/// 長老の台詞。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// 頼む
    Request,
    /// 念を押す
    Remind,
    /// 礼を言う
    Thanks,
}

/// 受け付けなかった理由(SPEC 4.1)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Ignore {
    /// 始める前
    NotStarted,
    /// 2回目の `start`
    AlreadyStarted,
    /// 決着の後
    Finished,
    /// そのシーンにないコマンド
    NotHere,
    /// お金が足りない
    NoGold,
    /// 薬が3つ
    BagFull,
    /// 剣はもう持っている
    HaveSword,
    /// HP が満タン
    FullHp,
    /// 壁か森の外
    Wall,
    /// 薬がない
    NoPotion,
}

impl From<DrinkError> for Ignore {
    fn from(e: DrinkError) -> Self {
        match e {
            DrinkError::NoPotion => Ignore::NoPotion,
            DrinkError::FullHp => Ignore::FullHp,
        }
    }
}

/// 状態全体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errand {
    /// 局面
    pub phase: Phase,
    /// 勇者(戦闘中は戦闘が写しを持ち、こちらは入ったときのまま)
    pub hero: Hero,
    /// 頼まれ事
    pub quest: Quest,
    /// 森を歩いた数(時計)
    pub steps: u32,
    /// 戦った回数
    pub battles: u32,
    /// 乱数(戦闘中は戦闘が持つので `None`。I-03)
    pub rng: Option<Rng>,
}

impl Default for Errand {
    fn default() -> Self {
        Errand {
            phase: Phase::Ready,
            hero: Hero::default(),
            quest: Quest::NotAsked,
            steps: 0,
            battles: 0,
            rng: Some(Rng::new(0)),
        }
    }
}

/// 出来事(SPEC 6 章)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// 始めた
    Started {
        /// シード
        seed: u64,
    },
    /// 長老と話した
    Talked {
        /// 台詞
        line: Line,
    },
    /// 買った
    Bought {
        /// 品
        item: Item,
        /// 残りのお金
        gold: u16,
    },
    /// 宿で休んだ
    Rested,
    /// 森へ出た
    WentOut,
    /// 村へ戻った
    CameHome,
    /// 歩いた
    Walked {
        /// 着いた位置
        to: Pos,
    },
    /// 森で薬を飲んだ
    Drank {
        /// 戻った後の HP
        hp: u16,
    },
    /// 敵と出会った
    Encountered {
        /// 敵
        foe: Foe,
    },
    /// 戦闘の出来事(子のイベントをそのまま包む)
    Battle(battle::Event),
    /// 戦闘が終わった
    BattleEnded {
        /// 決着
        result: BattleEnd,
    },
    /// 決着した
    Finished {
        /// 結果
        result: End,
    },
    /// 受け付けなかった
    Ignored {
        /// 理由
        reason: Ignore,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Errand, Event>;

impl Errand {
    /// 村で、決着の前か。そうでなければ理由。
    fn in_town(&self) -> Result<(), Ignore> {
        match self.phase {
            Phase::Town => Ok(()),
            ref p => Err(common_reason(p)),
        }
    }

    /// 森にいれば位置。
    pub fn field_pos(&self) -> Option<Pos> {
        match self.phase {
            Phase::Field { at } => Some(at),
            _ => None,
        }
    }

    /// 戦闘の状態(戦闘中だけ)。
    pub fn battle(&self) -> Option<&Battle> {
        match &self.phase {
            Phase::Battle { battle, .. } => Some(battle),
            _ => None,
        }
    }

    /// いまの勇者(戦闘中は戦闘の写し)。
    pub fn current_hero(&self) -> Hero {
        self.battle().map_or(self.hero, |b| b.hero)
    }

    /// 森の乱数(戦闘中でなければ必ずある。I-03)。
    fn rng(&mut self) -> &mut Rng {
        self.rng.as_mut().expect("戦闘中でなければ乱数を持つ(I-03)")
    }

    /// R-030 戦闘に入る。全体の乱数を戦闘へ預ける。
    fn enter_battle(&mut self, at: Pos, foe: Foe, events: &mut Vec<Event>) {
        self.battles += 1;
        let rng = self.rng.take().expect("戦闘の外では乱数を持つ(I-03)");
        self.phase = Phase::Battle {
            at,
            battle: Battle::new(self.hero, foe, rng),
        };
        events.push(Event::Encountered { foe });
    }

    /// 戦闘中のコマンドを子のルール集合へ委譲する(R-030・R-031)。
    fn delegate(self, command: battle::rules::Command) -> Outcome {
        let Errand {
            phase: Phase::Battle { at, battle },
            ..
        } = &self
        else {
            let reason = common_reason(&self.phase);
            return ignored(self, reason);
        };
        let at = *at;
        // 子の結果を全体へ持ち上げ(出来事を包み、戦闘の状態を局面に戻す)、続けて決着を見る
        battle::rules::Rules::handle(battle.clone(), command)
            .map_events(Event::Battle)
            .map_state(|battle| Errand {
                phase: Phase::Battle { at, battle },
                ..self
            })
            .then(Errand::settle_battle)
    }

    /// R-031 戦闘が終わっていれば、勇者と乱数を戻して森か決着へ移る。
    fn settle_battle(mut self) -> Outcome {
        let Phase::Battle { at, battle } = &self.phase else {
            return Outcome::unchanged(self);
        };
        let Some(end) = battle.end() else {
            return Outcome::unchanged(self);
        };
        let (at, battle) = (*at, battle.clone());
        let mut events = Vec::new();
        self.leave_battle(at, battle, end, &mut events);
        Outcome {
            state: self,
            events,
        }
    }

    /// R-031 戦闘が終わる。勇者の写しと乱数を戻す。
    fn leave_battle(&mut self, at: Pos, battle: Battle, end: BattleEnd, events: &mut Vec<Event>) {
        let def = battle.def();
        self.hero = battle.hero;
        self.rng = Some(battle.rng);
        events.push(Event::BattleEnded { result: end });
        match end {
            BattleEnd::Won { gold } => {
                self.hero.earn(gold);
                if def.herb {
                    self.quest = self.quest.max(Quest::HaveHerb);
                }
                self.phase = Phase::Field { at };
            }
            BattleEnd::Fled => self.phase = Phase::Field { at },
            BattleEnd::Lost => self.finish(End::GameOver { foe: battle.foe }, events),
        }
    }

    /// R-060 決着。
    fn finish(&mut self, result: End, events: &mut Vec<Event>) {
        self.phase = Phase::Finished(result);
        events.push(Event::Finished { result });
    }
}

/// 村・森・戦闘のどこでもないとき、または違うシーンにいるときの理由。
fn common_reason(phase: &Phase) -> Ignore {
    match phase {
        Phase::Ready => Ignore::NotStarted,
        Phase::Finished(_) => Ignore::Finished,
        _ => Ignore::NotHere,
    }
}

fn ignored(state: Errand, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { reason })
}

/// 開始局面 `forest`: `start <seed>`・`talk`・`go_out` の直後(SPEC 12 章)。
pub fn at_forest(seed: u64) -> Errand {
    let mut s = rules::Rules::handle(Errand::default(), rules::Command::Start { seed }).state;
    s = rules::Rules::handle(s, rules::Command::Talk).state;
    rules::Rules::handle(s, rules::Command::GoOut).state
}

/// 開始局面 `boss`: 剣と薬3つを持ち HP 満タンで、ヌシの1つ下のマスにいる(SPEC 12 章)。
pub fn before_boss(seed: u64) -> Errand {
    let mut s = at_forest(seed);
    s.hero.sword = true;
    s.hero.potions = MAX_POTIONS;
    let b = field::boss_pos();
    s.phase = Phase::Field {
        at: Pos { x: b.x, y: b.y - 1 },
    };
    s
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// R-001 始める
    #[rule(command)]
    pub fn start(state: Errand, seed: u64) -> Outcome {
        match state.phase {
            Phase::Ready => {}
            Phase::Finished(_) => return ignored(state, Ignore::Finished),
            _ => return ignored(state, Ignore::AlreadyStarted),
        }
        let s = Errand {
            phase: Phase::Town,
            rng: Some(Rng::new(seed)),
            ..Errand::default()
        };
        Outcome::only_event(s, Event::Started { seed })
    }

    /// R-010 長老と話す
    #[rule(command)]
    pub fn talk(mut state: Errand) -> Outcome {
        if let Err(r) = state.in_town() {
            return ignored(state, r);
        }
        let mut events = Vec::new();
        let line = match state.quest {
            Quest::NotAsked => {
                state.quest = Quest::Asked;
                Line::Request
            }
            Quest::Asked => Line::Remind,
            Quest::HaveHerb | Quest::Done => {
                state.quest = Quest::Done;
                Line::Thanks
            }
        };
        events.push(Event::Talked { line });
        if state.quest == Quest::Done {
            state.finish(End::Clear, &mut events);
        }
        Outcome { state, events }
    }

    /// R-011 買う
    #[rule(command)]
    pub fn buy(mut state: Errand, item: Item) -> Outcome {
        if let Err(r) = state.in_town() {
            return ignored(state, r);
        }
        let hero = state.hero;
        let blocked = match item {
            Item::Potion if hero.potions >= MAX_POTIONS => Some(Ignore::BagFull),
            Item::Sword if hero.sword => Some(Ignore::HaveSword),
            _ if hero.gold < item.price() => Some(Ignore::NoGold),
            _ => None,
        };
        if let Some(r) = blocked {
            return ignored(state, r);
        }
        let hero = &mut state.hero;
        hero.gold -= item.price();
        match item {
            Item::Potion => hero.potions += 1,
            Item::Sword => hero.sword = true,
        }
        let gold = hero.gold;
        Outcome::only_event(state, Event::Bought { item, gold })
    }

    /// R-012 宿で休む
    #[rule(command)]
    pub fn rest(mut state: Errand) -> Outcome {
        if let Err(r) = state.in_town() {
            return ignored(state, r);
        }
        if state.hero.hp >= MAX_HP {
            return ignored(state, Ignore::FullHp);
        }
        if state.hero.gold < INN_PRICE {
            return ignored(state, Ignore::NoGold);
        }
        state.hero.gold -= INN_PRICE;
        state.hero.hp = MAX_HP;
        Outcome::only_event(state, Event::Rested)
    }

    /// R-013 森へ出る
    #[rule(command)]
    pub fn go_out(mut state: Errand) -> Outcome {
        if let Err(r) = state.in_town() {
            return ignored(state, r);
        }
        state.phase = Phase::Field { at: field::ENTRY };
        Outcome::only_event(state, Event::WentOut)
    }

    /// R-020 歩く(移動の判定は field.rs の関数)
    #[rule(command)]
    pub fn walk(mut state: Errand, dir: Dir) -> Outcome {
        let Some(at) = state.field_pos() else {
            let reason = common_reason(&state.phase);
            return ignored(state, reason);
        };
        let Some((to, tile)) = field::step(at, dir) else {
            return ignored(state, Ignore::Wall);
        };
        state.steps += 1;
        let mut events = vec![Event::Walked { to }];
        match tile {
            Tile::Town => {
                state.phase = Phase::Town;
                events.push(Event::CameHome);
            }
            Tile::Boss if state.quest < Quest::HaveHerb => {
                state.phase = Phase::Field { at: to };
                state.enter_battle(to, Foe::Boss, &mut events);
            }
            Tile::Boss => state.phase = Phase::Field { at: to },
            Tile::Grass => {
                state.phase = Phase::Field { at: to };
                if state.rng().below(8) == 0 {
                    let foe = if to.y >= field::WOLF_FROM_Y {
                        Foe::Wolf
                    } else {
                        Foe::Slime
                    };
                    state.enter_battle(to, foe, &mut events);
                }
            }
            Tile::Wall => unreachable!("field::step は壁を返さない"),
        }
        Outcome { state, events }
    }

    /// R-022 薬(森では飲む、戦闘では子の `potion` に委譲する)
    #[rule(command)]
    pub fn potion(mut state: Errand) -> Outcome {
        match state.phase {
            Phase::Field { .. } => {
                if let Err(e) = state.hero.can_drink() {
                    return ignored(state, e.into());
                }
                let hp = state.hero.drink();
                Outcome::only_event(state, Event::Drank { hp })
            }
            Phase::Battle { .. } => state.delegate(battle::rules::Command::Potion),
            ref p => {
                let reason = common_reason(p);
                ignored(state, reason)
            }
        }
    }

    /// 戦闘: 攻撃(子へ委譲)
    #[rule(command)]
    pub fn attack(state: Errand) -> Outcome {
        state.delegate(battle::rules::Command::Attack)
    }

    /// 戦闘: 防御(子へ委譲)
    #[rule(command)]
    pub fn defend(state: Errand) -> Outcome {
        state.delegate(battle::rules::Command::Defend)
    }

    /// 戦闘: 逃げる(子へ委譲)
    #[rule(command)]
    pub fn run(state: Errand) -> Outcome {
        state.delegate(battle::rules::Command::Run)
    }

    /// 進行の状態(SPEC 9 章)。行動駆動なので、決着まで入力を待つ
    #[rule(status)]
    pub fn status(state: &Errand) -> omochabox::Status {
        match state.phase {
            Phase::Finished(End::Clear) => omochabox::Status::finished("clear")
                .attr("steps", i64::from(state.steps))
                .attr("battles", i64::from(state.battles))
                .attr("gold", i64::from(state.hero.gold)),
            Phase::Finished(End::GameOver { foe }) => omochabox::Status::finished("gameover")
                .attr("steps", i64::from(state.steps))
                .attr("battles", i64::from(state.battles))
                .attr("foe", foe.to_string()),
            _ => omochabox::Status::awaiting(),
        }
    }

    /// 時計: 森を歩いた数
    #[rule(clock)]
    pub fn clock(state: &Errand) -> Option<u64> {
        Some(u64::from(state.steps))
    }
}

/// 先読みの遊び手が乱数の未来を見ないようにする。戦闘中は戦闘が持つ乱数を入れ替える。
impl omochabox::Reseed for rules::Rules {
    fn reseed(state: &mut Errand, seed: u64) {
        match &mut state.phase {
            Phase::Battle { battle, .. } => battle.rng = Rng::new(seed),
            _ => state.rng = Some(Rng::new(seed)),
        }
    }
}
