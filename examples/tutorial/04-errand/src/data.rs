//! 定義データ(SPEC 10 章): 勇者・敵・店。通常の敵とヌシの違いのうち、値で書けるものはここに置く。

/// 勇者の最大 HP。
pub const MAX_HP: u16 = 30;
/// 持てる薬の数。
pub const MAX_POTIONS: u8 = 3;
/// お金の上限。
pub const MAX_GOLD: u16 = 999;
/// 薬で戻る HP。
pub const POTION_HEAL: u16 = 15;
/// 勇者の攻撃(剣なし・剣あり)。
pub const HERO_ATK: u16 = 6;
/// 剣を持ったときの攻撃。
pub const SWORD_ATK: u16 = 10;
/// 勇者の守り。
pub const HERO_DEF: u16 = 2;
/// 怒ったときに足す攻撃。
pub const ANGER_ATK: u16 = 3;
/// 溜めを使う敵が力をためる間隔(敵の行動の回数)。
pub const CHARGE_EVERY: u32 = 3;

/// 勇者。戦闘に入るときに写して渡し、終わると戻す(SPEC 3 章)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hero {
    /// HP(0〜30)
    pub hp: u16,
    /// お金
    pub gold: u16,
    /// 薬の数(0〜3)
    pub potions: u8,
    /// 剣を持つか
    pub sword: bool,
}

impl Default for Hero {
    fn default() -> Self {
        Hero {
            hp: MAX_HP,
            gold: 10,
            potions: 1,
            sword: false,
        }
    }
}

impl Hero {
    /// 攻撃(K-01)。
    pub fn atk(&self) -> u16 {
        if self.sword {
            SWORD_ATK
        } else {
            HERO_ATK
        }
    }

    /// 薬を飲めるか(飲めなければ理由)。
    pub fn can_drink(&self) -> Result<(), DrinkError> {
        if self.potions == 0 {
            Err(DrinkError::NoPotion)
        } else if self.hp >= MAX_HP {
            Err(DrinkError::FullHp)
        } else {
            Ok(())
        }
    }

    /// 薬を飲む(飲めることは確かめ済み)。戻った後の HP。
    pub fn drink(&mut self) -> u16 {
        self.potions -= 1;
        self.hp = (self.hp + POTION_HEAL).min(MAX_HP);
        self.hp
    }

    /// お金を足す(上限で止める)。
    pub fn earn(&mut self, gold: u16) {
        self.gold = self.gold.saturating_add(gold).min(MAX_GOLD);
    }
}

/// 薬を飲めない理由(村・森・戦闘で共通)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrinkError {
    /// 薬がない
    NoPotion,
    /// HP が満タン
    FullHp,
}

/// 敵の種類。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, omochabox::Arg)]
pub enum Foe {
    /// スライム
    Slime,
    /// オオカミ
    Wolf,
    /// 森のヌシ
    Boss,
}

/// 敵の定義(値で書ける違い。SPEC 1.4)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoeDef {
    /// HP
    pub hp: u16,
    /// 攻撃
    pub atk: u16,
    /// 守り
    pub def: u16,
    /// 倒したときのお金
    pub gold: u16,
    /// 逃げられるか
    pub can_run: bool,
    /// 力をためるか(B-014)
    pub charges: bool,
    /// HP が半分を切ると怒るか(B-016)
    pub enrages: bool,
    /// 倒すと薬草が手に入るか
    pub herb: bool,
}

impl Foe {
    /// 定義。
    pub fn def(self) -> FoeDef {
        let plain = FoeDef {
            hp: 0,
            atk: 0,
            def: 0,
            gold: 0,
            can_run: true,
            charges: false,
            enrages: false,
            herb: false,
        };
        match self {
            Foe::Slime => FoeDef {
                hp: 8,
                atk: 4,
                def: 1,
                gold: 4,
                ..plain
            },
            Foe::Wolf => FoeDef {
                hp: 14,
                atk: 7,
                def: 2,
                gold: 9,
                ..plain
            },
            Foe::Boss => FoeDef {
                hp: 40,
                atk: 9,
                def: 3,
                gold: 0,
                can_run: false,
                charges: true,
                enrages: true,
                herb: true,
            },
        }
    }
}

/// 店の品。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Item {
    /// 薬(HP +15)
    Potion,
    /// 剣(攻撃 6 → 10)
    Sword,
}

impl Item {
    /// 値段。
    pub fn price(self) -> u16 {
        match self {
            Item::Potion => 8,
            Item::Sword => 25,
        }
    }
}

/// 宿の値段。
pub const INN_PRICE: u16 = 6;
