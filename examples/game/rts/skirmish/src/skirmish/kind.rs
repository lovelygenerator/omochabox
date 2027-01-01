//! ユニットの種類と、その定義の表(SPEC 10 章)。種類ごとの違いは型を分けずにデータで持つ。

use crate::Hp;

/// ユニットの種類。相性は 歩兵 → 騎兵 → 弓兵 → 歩兵(矢印の先に強い)。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, omochabox::Arg)]
#[arg(what = "ユニットの種類")]
pub enum Kind {
    /// 歩兵: 硬くて安い。騎兵に強い
    #[arg(alias = "歩兵")]
    Infantry,
    /// 弓兵: 射程が長く、もろい。歩兵に強い
    #[arg(alias = "弓兵")]
    Archer,
    /// 騎兵: 速い。弓兵に強い
    #[arg(alias = "騎兵")]
    Cavalry,
}

/// 種類の定義。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KindDef {
    /// 最大の体力
    pub hp: Hp,
    /// 1回の攻撃のダメージ(有利な相手には2倍)
    pub attack: u32,
    /// 攻撃が届く距離
    pub range: i32,
    /// 攻撃してから次に攻撃できるまでのティック数
    pub cooldown: u8,
    /// 1ティックに各軸で進める距離
    pub speed: i32,
    /// 視界(この距離以内の相手が見える。索敵にも使う)
    pub sight: i32,
    /// 生産の費用
    pub cost: u32,
    /// 生産にかかるティック数
    pub build: u32,
    /// 有利な相手(ダメージ2倍)
    pub beats: Kind,
}

const INFANTRY: KindDef = KindDef {
    hp: Hp(60),
    attack: 8,
    range: 16,
    cooldown: 20,
    speed: 3,
    sight: 140,
    cost: 50,
    build: 90,
    beats: Kind::Cavalry,
};

const ARCHER: KindDef = KindDef {
    hp: Hp(35),
    attack: 8,
    range: 110,
    cooldown: 30,
    speed: 3,
    sight: 160,
    cost: 60,
    build: 120,
    beats: Kind::Infantry,
};

const CAVALRY: KindDef = KindDef {
    hp: Hp(50),
    attack: 10,
    range: 16,
    cooldown: 25,
    speed: 6,
    sight: 150,
    cost: 80,
    build: 150,
    beats: Kind::Archer,
};

/// 種類の中でいちばん長い視界(近傍の格子の1マスの大きさに使う)。
pub const MAX_SIGHT: i32 = 160;

impl Kind {
    /// 定義の表。
    pub const fn def(self) -> &'static KindDef {
        match self {
            Kind::Infantry => &INFANTRY,
            Kind::Archer => &ARCHER,
            Kind::Cavalry => &CAVALRY,
        }
    }

    /// K-01: `self` が `target` を攻撃するときのダメージ。
    pub fn damage_to(self, target: Kind) -> u32 {
        let def = self.def();
        if def.beats == target {
            def.attack * 2
        } else {
            def.attack
        }
    }
}
