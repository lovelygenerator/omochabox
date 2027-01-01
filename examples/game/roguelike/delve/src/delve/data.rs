//! delve の定義データ(SPEC 10 章)・座標と方向(3 章)・乱数(8 章)。

use std::fmt;
use std::str::FromStr;

use omochabox_kit::{Coord, Grid};

/// マップの幅。
pub const W: i32 = 60;
/// マップの高さ。
pub const H: i32 = 24;
/// マップの格子(幅 `W`・高さ `H`。升の並びは読む順)。
pub type Map<T> = Grid<T, { W as usize }, { H as usize }>;
/// 最深の階。
pub const LAST_FLOOR: u8 = 10;
/// 持ち物の上限。
pub const MAX_INVENTORY: usize = 20;

// ---------------------------------------------------------------------------
// 乱数(K-01。`omochabox::Rng` を使う)
// ---------------------------------------------------------------------------

pub use omochabox::Rng;

/// 0 以上 `n` 未満の i32(`n ≥ 1`)。
pub fn int(rng: &mut Rng, n: i32) -> i32 {
    rng.below(n as u64) as i32
}

// ---------------------------------------------------------------------------
// 座標と方向
// ---------------------------------------------------------------------------

/// 座標 `(x, y)`。左上が `(0, 0)`。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos {
    /// 右に増える
    pub x: i32,
    /// 下に増える
    pub y: i32,
}

impl Coord for Pos {
    fn xy(self) -> (i32, i32) {
        (self.x, self.y)
    }
    fn from_xy(x: i32, y: i32) -> Self {
        Pos::new(x, y)
    }
}

impl Pos {
    /// 座標を作る。
    pub const fn new(x: i32, y: i32) -> Pos {
        Pos { x, y }
    }

    /// 方向に1マス進めた座標。
    pub fn step(self, d: Dir) -> Pos {
        let (dx, dy) = d.delta();
        Pos::new(self.x + dx, self.y + dy)
    }

    /// マップの内側か。
    pub fn inside(self) -> bool {
        Map::<()>::contains(self.x, self.y)
    }

    /// チェビシェフ距離。
    pub fn dist(self, other: Pos) -> i32 {
        (self.x - other.x).abs().max((self.y - other.y).abs())
    }
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({},{})", self.x, self.y)
    }
}

impl fmt::Debug for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// 8方向。宣言の順が同点を解く「方向の順」。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Dir {
    /// 北
    N,
    /// 北東
    Ne,
    /// 東
    E,
    /// 南東
    Se,
    /// 南
    S,
    /// 南西
    Sw,
    /// 西
    W,
    /// 北西
    Nw,
}

impl Dir {
    /// 方向の順。
    pub const ALL: [Dir; 8] = [
        Dir::N,
        Dir::Ne,
        Dir::E,
        Dir::Se,
        Dir::S,
        Dir::Sw,
        Dir::W,
        Dir::Nw,
    ];

    /// `(dx, dy)`。
    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::N => (0, -1),
            Dir::Ne => (1, -1),
            Dir::E => (1, 0),
            Dir::Se => (1, 1),
            Dir::S => (0, 1),
            Dir::Sw => (-1, 1),
            Dir::W => (-1, 0),
            Dir::Nw => (-1, -1),
        }
    }

    /// 斜めか。
    pub fn diagonal(self) -> bool {
        let (dx, dy) = self.delta();
        dx != 0 && dy != 0
    }

    /// 台本での名前。
    pub fn name(self) -> &'static str {
        match self {
            Dir::N => "n",
            Dir::Ne => "ne",
            Dir::E => "e",
            Dir::Se => "se",
            Dir::S => "s",
            Dir::Sw => "sw",
            Dir::W => "w",
            Dir::Nw => "nw",
        }
    }
}

impl fmt::Display for Dir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// 名前を読めなかった(方向・敵・アイテム・罠の識別子)。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseNameError {
    what: &'static str,
    text: String,
}

impl fmt::Display for ParseNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}「{}」を読めません", self.what, self.text)
    }
}

impl std::error::Error for ParseNameError {}

fn parse_by_name<T: Copy>(
    all: &[T],
    name: fn(T) -> &'static str,
    what: &'static str,
    s: &str,
) -> Result<T, ParseNameError> {
    all.iter()
        .copied()
        .find(|&v| name(v) == s)
        .ok_or_else(|| ParseNameError {
            what,
            text: s.to_string(),
        })
}

impl FromStr for Dir {
    type Err = ParseNameError;

    fn from_str(s: &str) -> Result<Dir, ParseNameError> {
        parse_by_name(&Dir::ALL, Dir::name, "方向", s)
    }
}

// ---------------------------------------------------------------------------
// 地形
// ---------------------------------------------------------------------------

/// 地形。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tile {
    /// 壁
    #[default]
    Wall,
    /// 部屋の床(入口を含む)
    Floor,
    /// 通路
    Corridor,
    /// 下り階段
    Stairs,
}

impl Tile {
    /// 地図の文字。
    pub fn glyph(self) -> char {
        match self {
            Tile::Wall => '#',
            Tile::Floor => '.',
            Tile::Corridor => ',',
            Tile::Stairs => '>',
        }
    }
}

// ---------------------------------------------------------------------------
// 敵(10.1)
// ---------------------------------------------------------------------------

/// 速さ。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Speed {
    /// 1ターン2回
    Fast,
    /// 1ターン1回
    Normal,
    /// 偶数ターンだけ
    Slow,
}

impl Speed {
    /// 1段下げる(遅らせの杖)。
    pub fn slower(self) -> Speed {
        match self {
            Speed::Fast => Speed::Normal,
            Speed::Normal | Speed::Slow => Speed::Slow,
        }
    }
}

/// 敵の種類。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum MonsterKind {
    /// ねばねば
    Slime,
    /// ひらひら(ふらつき)
    Bat,
    /// やり兵
    Spearman,
    /// こそどろ(盗んでワープ、逃げる)
    Thief,
    /// いしゆみ(射撃)
    Archer,
    /// はやて(倍速)
    Gale,
    /// のろがめ(鈍足)
    Tortoise,
    /// ほのおとかげ(ブレス)
    Drake,
}

/// 敵の定義(10.1 の1行)。
#[derive(Clone, Copy, Debug)]
pub struct MonsterDef {
    /// 識別子
    pub id: &'static str,
    /// 名前
    pub name: &'static str,
    /// 地図の文字
    pub glyph: char,
    /// 最大 HP
    pub hp: i32,
    /// 攻撃
    pub attack: i32,
    /// 防御
    pub defense: i32,
    /// 経験値
    pub exp: u32,
    /// 速さ
    pub speed: Speed,
    /// 命中率(%)
    pub hit: u64,
    /// 出る階(下限・上限)
    pub floors: (u8, u8),
}

impl MonsterKind {
    /// 10.1 の表の順。
    pub const ALL: [MonsterKind; 8] = [
        MonsterKind::Slime,
        MonsterKind::Bat,
        MonsterKind::Spearman,
        MonsterKind::Thief,
        MonsterKind::Archer,
        MonsterKind::Gale,
        MonsterKind::Tortoise,
        MonsterKind::Drake,
    ];

    /// 定義。
    pub fn def(self) -> MonsterDef {
        use MonsterKind::*;
        use Speed::*;
        let d = |id, name, glyph, hp, attack, defense, exp, speed, hit, floors| MonsterDef {
            id,
            name,
            glyph,
            hp,
            attack,
            defense,
            exp,
            speed,
            hit,
            floors,
        };
        match self {
            Slime => d("slime", "ねばねば", 's', 6, 3, 1, 2, Normal, 85, (1, 4)),
            Bat => d("bat", "ひらひら", 'b', 8, 3, 1, 4, Normal, 70, (1, 5)),
            Spearman => d("spearman", "やり兵", 'p', 16, 5, 3, 8, Normal, 85, (2, 7)),
            Thief => d("thief", "こそどろ", 't', 12, 2, 2, 10, Normal, 85, (3, 8)),
            Archer => d("archer", "いしゆみ", 'a', 14, 4, 2, 12, Normal, 85, (4, 9)),
            Gale => d("gale", "はやて", 'g', 16, 5, 3, 16, Fast, 85, (5, 10)),
            Tortoise => d("tortoise", "のろがめ", 'T', 32, 8, 9, 20, Slow, 85, (6, 10)),
            Drake => d(
                "drake",
                "ほのおとかげ",
                'd',
                40,
                10,
                6,
                40,
                Normal,
                85,
                (7, 10),
            ),
        }
    }

    fn id(self) -> &'static str {
        self.def().id
    }

    /// 階 `floor` に出る種類(表の順)。
    pub fn on_floor(floor: u8) -> Vec<MonsterKind> {
        MonsterKind::ALL
            .iter()
            .copied()
            .filter(|k| {
                let (lo, hi) = k.def().floors;
                (lo..=hi).contains(&floor)
            })
            .collect()
    }
}

impl fmt::Display for MonsterKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl FromStr for MonsterKind {
    type Err = ParseNameError;

    fn from_str(s: &str) -> Result<MonsterKind, ParseNameError> {
        parse_by_name(&MonsterKind::ALL, MonsterKind::id, "敵の種類", s)
    }
}

// ---------------------------------------------------------------------------
// アイテム(10.2・10.3)
// ---------------------------------------------------------------------------

/// アイテムの分類。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Category {
    /// 薬
    Potion,
    /// 巻物
    Scroll,
    /// 杖
    Staff,
    /// 武器
    Weapon,
    /// 盾
    Shield,
    /// 食料
    Food,
    /// 石
    Stone,
}

impl Category {
    /// 地図の文字。
    pub fn glyph(self) -> char {
        match self {
            Category::Potion => '!',
            Category::Scroll => '?',
            Category::Staff => '/',
            Category::Weapon => ')',
            Category::Shield => '[',
            Category::Food => '%',
            Category::Stone => '*',
        }
    }

    /// 未識別がありうる分類(薬・巻物・杖)。
    pub fn has_looks(self) -> bool {
        matches!(self, Category::Potion | Category::Scroll | Category::Staff)
    }

    /// 見た目の名前(10.3)。
    pub fn look_name(self, look: u8) -> &'static str {
        const POTIONS: [&str; 4] = ["あかい薬", "あおい薬", "きいろい薬", "しろい薬"];
        const SCROLLS: [&str; 4] = ["古い巻物", "黄ばんだ巻物", "破れた巻物", "焦げた巻物"];
        const STAFFS: [&str; 3] = ["曲がった杖", "細い杖", "節のある杖"];
        let i = look as usize;
        match self {
            Category::Potion => POTIONS[i],
            Category::Scroll => SCROLLS[i],
            Category::Staff => STAFFS[i],
            _ => "?",
        }
    }
}

/// アイテムの種類。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ItemKind {
    /// 回復薬
    Heal,
    /// 力の薬
    Power,
    /// 毒薬
    Poison,
    /// 眠り薬
    Drowse,
    /// 識別の巻物
    Identify,
    /// 地図の巻物
    Map,
    /// 眠りの巻物
    Slumber,
    /// 祝いの巻物
    Bless,
    /// 押し返しの杖
    Blow,
    /// 遅らせの杖
    Slow,
    /// 入れ替えの杖
    Swap,
    /// 棍棒
    Club,
    /// 剣
    Sword,
    /// 大斧
    Axe,
    /// 革の盾
    Leather,
    /// 鉄の盾
    Iron,
    /// 大盾
    Great,
    /// 干し肉
    Jerky,
    /// 携帯食
    Ration,
    /// 石
    Stone,
}

/// アイテムの定義(10.2 の1行)。
#[derive(Clone, Copy, Debug)]
pub struct ItemDef {
    /// 識別子
    pub id: &'static str,
    /// 本当の名前
    pub name: &'static str,
    /// 分類
    pub category: Category,
    /// 生成の重み
    pub weight: u64,
    /// 武器・盾の値
    pub value: i32,
}

impl ItemKind {
    /// 10.2 の表の順。
    pub const ALL: [ItemKind; 20] = [
        ItemKind::Heal,
        ItemKind::Power,
        ItemKind::Poison,
        ItemKind::Drowse,
        ItemKind::Identify,
        ItemKind::Map,
        ItemKind::Slumber,
        ItemKind::Bless,
        ItemKind::Blow,
        ItemKind::Slow,
        ItemKind::Swap,
        ItemKind::Club,
        ItemKind::Sword,
        ItemKind::Axe,
        ItemKind::Leather,
        ItemKind::Iron,
        ItemKind::Great,
        ItemKind::Jerky,
        ItemKind::Ration,
        ItemKind::Stone,
    ];

    /// 重みの合計(K-20)。
    pub const TOTAL_WEIGHT: u64 = 86;

    /// 定義。
    pub fn def(self) -> ItemDef {
        use Category::*;
        use ItemKind::*;
        let d = |id, name, category, weight, value| ItemDef {
            id,
            name,
            category,
            weight,
            value,
        };
        match self {
            Heal => d("heal", "回復薬", Potion, 6, 0),
            Power => d("power", "力の薬", Potion, 6, 0),
            Poison => d("poison", "毒薬", Potion, 6, 0),
            Drowse => d("drowse", "眠り薬", Potion, 6, 0),
            Identify => d("identify", "識別の巻物", Scroll, 5, 0),
            Map => d("map", "地図の巻物", Scroll, 5, 0),
            Slumber => d("slumber", "眠りの巻物", Scroll, 5, 0),
            Bless => d("bless", "祝いの巻物", Scroll, 5, 0),
            Blow => d("blow", "押し返しの杖", Staff, 3, 0),
            Slow => d("slow", "遅らせの杖", Staff, 3, 0),
            Swap => d("swap", "入れ替えの杖", Staff, 3, 0),
            Club => d("club", "棍棒", Weapon, 3, 2),
            Sword => d("sword", "剣", Weapon, 3, 5),
            Axe => d("axe", "大斧", Weapon, 3, 8),
            Leather => d("leather", "革の盾", Shield, 3, 2),
            Iron => d("iron", "鉄の盾", Shield, 3, 5),
            Great => d("great", "大盾", Shield, 3, 8),
            Jerky => d("jerky", "干し肉", Food, 8, 0),
            Ration => d("ration", "携帯食", Food, 2, 0),
            ItemKind::Stone => d("stone", "石", Category::Stone, 5, 0),
        }
    }

    fn id(self) -> &'static str {
        self.def().id
    }

    /// 分類。
    pub fn category(self) -> Category {
        self.def().category
    }

    /// 薬・巻物・杖の中での番号(薬 0〜3、巻物 0〜3、杖 0〜2)と、識別の表の添字(0〜10)。
    pub fn look_slot(self) -> Option<(usize, usize)> {
        let i = ItemKind::ALL.iter().position(|&k| k == self).unwrap_or(0);
        match self.category() {
            Category::Potion => Some((i, i)),
            Category::Scroll => Some((i - 4, i)),
            Category::Staff => Some((i - 8, i)),
            _ => None,
        }
    }

    /// 識別の表の添字(0〜10)から種類に戻す。
    pub fn from_slot(slot: usize) -> ItemKind {
        ItemKind::ALL[slot]
    }
}

impl fmt::Display for ItemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl FromStr for ItemKind {
    type Err = ParseNameError;

    fn from_str(s: &str) -> Result<ItemKind, ParseNameError> {
        parse_by_name(&ItemKind::ALL, ItemKind::id, "アイテムの種類", s)
    }
}

/// アイテム1つ。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Item {
    /// 種類
    pub kind: ItemKind,
    /// 強化値(武器・盾)
    pub plus: u8,
    /// 残り回数(杖)
    pub charges: u8,
    /// 装備中か
    pub equipped: bool,
}

impl Item {
    /// 強化値 0・回数 0・装備していない。
    pub fn new(kind: ItemKind) -> Item {
        Item {
            kind,
            plus: 0,
            charges: 0,
            equipped: false,
        }
    }

    /// 分類。
    pub fn category(&self) -> Category {
        self.kind.category()
    }

    /// 本当の名前(R-071 の識別済みの表示: 杖は回数、武器・盾は強化値を付ける)。
    pub fn true_name(&self) -> String {
        let name = self.kind.def().name;
        match self.category() {
            Category::Staff => format!("{name}[{}]", self.charges),
            Category::Weapon | Category::Shield => format!("{name}+{}", self.plus),
            _ => name.to_string(),
        }
    }
}

/// K-20 アイテムの種類(と杖の回数・武器盾の強化値)を引く。
pub fn roll_item(rng: &mut Rng) -> Item {
    let mut r = rng.below(ItemKind::TOTAL_WEIGHT);
    let mut kind = ItemKind::Stone;
    for k in ItemKind::ALL {
        let w = k.def().weight;
        if r < w {
            kind = k;
            break;
        }
        r -= w;
    }
    let mut item = Item::new(kind);
    match kind.category() {
        Category::Staff => item.charges = 3 + rng.below(3) as u8,
        Category::Weapon | Category::Shield => item.plus = rng.below(3) as u8,
        _ => {}
    }
    item
}

/// K-21 その階に出る種類から1つ引く。
pub fn roll_monster(rng: &mut Rng, floor: u8) -> MonsterKind {
    let kinds = MonsterKind::on_floor(floor);
    kinds[rng.index(kinds.len())]
}

// ---------------------------------------------------------------------------
// 罠(10.4)
// ---------------------------------------------------------------------------

/// 罠の種類。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum TrapKind {
    /// 落とし穴
    Pit,
    /// 矢の罠
    Arrow,
    /// 眠りの霧
    Gas,
}

impl TrapKind {
    /// 表の順。
    pub const ALL: [TrapKind; 3] = [TrapKind::Pit, TrapKind::Arrow, TrapKind::Gas];

    fn id(self) -> &'static str {
        match self {
            TrapKind::Pit => "pit",
            TrapKind::Arrow => "arrow",
            TrapKind::Gas => "gas",
        }
    }

    /// 名前。
    pub fn name(self) -> &'static str {
        match self {
            TrapKind::Pit => "落とし穴",
            TrapKind::Arrow => "矢",
            TrapKind::Gas => "眠りの霧",
        }
    }
}

impl fmt::Display for TrapKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl FromStr for TrapKind {
    type Err = ParseNameError;

    fn from_str(s: &str) -> Result<TrapKind, ParseNameError> {
        parse_by_name(&TrapKind::ALL, TrapKind::id, "罠の種類", s)
    }
}
