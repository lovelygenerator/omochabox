//! delve のドメイン: ダンジョン(`Dungeon`)・イベント・ルール(SPEC 3〜9 章)。
//!
//! 時間は行動駆動: 1コマンド = プレイヤーの1行動 + 次に入力できるまでの時間の進行(R-040)。
//! `ON_STEP` は空で、台本の `step` は状態を変えない。
//! 乱数は進行用(状態に持つ)・見た目用・生成用(階ごとに作り直す)の3系統(K-02)。
//! 状態の項目は公開しない。見る人ごとの見え方は `view` モジュールの純粋関数で作る。

use std::collections::VecDeque;
use std::fmt;

pub mod check;
pub mod data;
pub mod gen;
pub mod view;

use data::{
    roll_monster, Category, Dir, Item, ItemKind, Map, MonsterKind, Pos, Rng, Speed, Tile, TrapKind,
    LAST_FLOOR, MAX_INVENTORY,
};

pub use check::check;
pub use view::{view, ItemView, MonsterView, Role, View};

// ---------------------------------------------------------------------------
// 部屋・敵・罠・プレイヤー
// ---------------------------------------------------------------------------

/// 部屋。`x, y, w, h` は内側の矩形。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Room {
    /// 内側の左端
    pub x: i32,
    /// 内側の上端
    pub y: i32,
    /// 内側の幅
    pub w: i32,
    /// 内側の高さ
    pub h: i32,
    /// 入口
    pub doors: Vec<Pos>,
}

impl Room {
    /// 内側のマスか。
    pub fn contains(&self, p: Pos) -> bool {
        (self.x..self.x + self.w).contains(&p.x) && (self.y..self.y + self.h).contains(&p.y)
    }

    /// この部屋に属するか(内側か入口)。
    pub fn belongs(&self, p: Pos) -> bool {
        self.contains(p) || self.doors.contains(&p)
    }

    /// 壁を含む外周の矩形の中か。
    pub fn outer_contains(&self, p: Pos) -> bool {
        (self.x - 1..=self.x + self.w).contains(&p.x)
            && (self.y - 1..=self.y + self.h).contains(&p.y)
    }

    /// 中心(R-042 の徘徊の目標)。
    pub fn center(&self) -> Pos {
        Pos::new(self.x + self.w / 2, self.y + self.h / 2)
    }
}

/// 敵の眠り。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sleep {
    /// 起きている
    None,
    /// 残りターン
    Turns(u8),
    /// 巣の眠り
    Den,
}

/// 敵の個体。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Monster {
    id: u32,
    kind: MonsterKind,
    pos: Pos,
    hp: i32,
    speed: Speed,
    sleep: Sleep,
    aware: bool,
    last_seen: Option<Pos>,
    wander: Option<usize>,
    carried: Option<Item>,
}

impl Monster {
    /// 起きていて気づいていない個体を作る。
    pub(crate) fn new(id: u32, kind: MonsterKind, pos: Pos) -> Monster {
        let def = kind.def();
        Monster {
            id,
            kind,
            pos,
            hp: def.hp,
            speed: def.speed,
            sleep: Sleep::None,
            aware: false,
            last_seen: None,
            wander: None,
            carried: None,
        }
    }

    /// 番号。
    pub fn id(&self) -> u32 {
        self.id
    }

    /// 種類。
    pub fn kind(&self) -> MonsterKind {
        self.kind
    }

    /// 位置。
    pub fn pos(&self) -> Pos {
        self.pos
    }
}

/// 罠。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Trap {
    /// 位置
    pub pos: Pos,
    /// 種類
    pub kind: TrapKind,
    /// 見つかっているか
    pub known: bool,
}

/// プレイヤー。
#[derive(Clone, PartialEq, Eq, Debug)]
struct Player {
    pos: Pos,
    hp: i32,
    max_hp: i32,
    strength: u8,
    level: u8,
    exp: u32,
    satiety: u8,
    regen: u32,
    sleep: u8,
    inventory: Vec<Item>,
}

impl Default for Player {
    /// K-10 初期値。
    fn default() -> Player {
        let mut club = Item::new(ItemKind::Club);
        club.equipped = true;
        Player {
            pos: Pos::default(),
            hp: 15,
            max_hp: 15,
            strength: 8,
            level: 1,
            exp: 0,
            satiety: 100,
            regen: 0,
            sleep: 0,
            inventory: vec![club, Item::new(ItemKind::Jerky)],
        }
    }
}

/// 死因。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cause {
    /// 敵
    Monster(MonsterKind),
    /// 空腹
    Hunger,
    /// 毒薬
    Poison,
    /// 落とし穴
    Pit,
    /// 矢の罠
    Arrow,
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::Monster(k) => write!(f, "{k}"),
            Cause::Hunger => f.write_str("hunger"),
            Cause::Poison => f.write_str("poison"),
            Cause::Pit => f.write_str("pit"),
            Cause::Arrow => f.write_str("arrow"),
        }
    }
}

/// 終わり方。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Finish {
    /// 10階で降りた
    Clear {
        /// ターン
        turn: u32,
        /// レベル
        level: u8,
    },
    /// HP が 0
    Dead {
        /// 階
        floor: u8,
        /// ターン
        turn: u32,
        /// 死因
        by: Cause,
    },
}

impl Finish {
    /// 進行の状態(決着)。結果は短い種類だけで、数値・原因は属性に置く。
    pub fn status(&self) -> omochabox::Status {
        match self {
            Finish::Clear { turn, level } => omochabox::Status::finished("clear")
                .attr("turn", *turn)
                .attr("level", *level),
            Finish::Dead { floor, turn, by } => omochabox::Status::finished("dead")
                .attr("floor", *floor)
                .attr("turn", *turn)
                .attr("by", by.to_string()),
        }
    }

    /// 結果のラベル(9 章)。
    pub fn label(&self) -> String {
        match self {
            Finish::Clear { turn, level } => format!("clear:turn={turn},level={level}"),
            Finish::Dead { floor, turn, by } => format!("dead:floor={floor},turn={turn},by={by}"),
        }
    }
}

// ---------------------------------------------------------------------------
// イベント
// ---------------------------------------------------------------------------

/// 攻撃した・された個体。表示のため敵は種類も持つ。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Actor {
    /// プレイヤー
    Player,
    /// 敵
    Monster {
        /// 番号
        id: u32,
        /// 種類
        kind: MonsterKind,
    },
}

/// イベントに載せるアイテム。本当の種類と、出た時点の識別の有無・見た目を持つ。
///
/// プレイヤーに見せる形は、出た時点で未識別なら本当の種類を `None` に伏せる(`redacted`)。
/// 見た目の名前は `category` と `look` から作れる。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ItemNote {
    /// アイテム(本当の種類)。ルールは常に `Some`。プレイヤーには未識別なら `None`
    pub item: Option<Item>,
    /// 分類(薬・巻物・杖など。見た目の名前に使う)
    pub category: Category,
    /// 出た時点で識別済みか(薬・巻物・杖以外は常に真)
    pub known: bool,
    /// 見た目の番号(薬・巻物・杖のみ意味がある)
    pub look: u8,
}

/// 仕込みの内容(5.9)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arrangement {
    /// 敵を置いた
    Place {
        /// 種類
        kind: MonsterKind,
        /// 位置
        at: Pos,
        /// 振った番号
        id: u32,
    },
    /// 持ち物に足した
    Give {
        /// 種類
        kind: ItemKind,
    },
    /// 罠を置いた
    Trap {
        /// 種類
        kind: TrapKind,
        /// 位置
        at: Pos,
    },
    /// 階を移った
    Warp {
        /// 階
        floor: u8,
    },
}

/// 無効な操作の理由(4 章。表の上から順に判定する)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ignore {
    /// 終了した後
    Finished,
    /// 開始前
    NotStarted,
    /// 開始済み
    AlreadyStarted,
    /// 壁・角抜け・通れない
    Blocked,
    /// 階段の上でない
    NotOnStairs,
    /// 持ち物の番号が範囲外
    NoItem,
    /// 杖は zap で振る
    UseZap,
    /// 武器・盾は equip で装備する
    UseEquip,
    /// 石は使えない
    CannotUse,
    /// 杖でない
    NotStaff,
    /// 装備中は投げられない
    Equipped,
    /// 足元にアイテムがある・階段
    Occupied,
    /// 武器・盾でない
    NotEquipment,
    /// 仕込み: 置けない位置
    BadPosition,
    /// 持ち物が20個
    InventoryFull,
    /// 1〜10 の外
    BadFloor,
}

/// イベント(6 章)。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// 開始した
    Started {
        /// シード
        seed: u64,
    },
    /// 階に入った
    Arrived {
        /// 階
        floor: u8,
    },
    /// プレイヤーが移った
    Moved {
        /// 移った先
        to: Pos,
    },
    /// 待った
    Waited,
    /// 攻撃が当たった
    Attacked {
        /// 攻撃した側
        by: Actor,
        /// 受けた側
        target: Actor,
        /// ダメージ
        damage: i32,
    },
    /// 攻撃が外れた
    Missed {
        /// 攻撃した側
        by: Actor,
        /// 狙われた側
        target: Actor,
    },
    /// 射撃(K-13)
    Shot {
        /// 撃った敵
        by: Actor,
        /// 当たったか
        hit: bool,
        /// ダメージ
        damage: i32,
    },
    /// ブレス(K-14)
    Breathed {
        /// 吐いた敵
        by: Actor,
        /// ダメージ
        damage: i32,
    },
    /// 敵が倒れた
    Killed {
        /// 番号
        id: u32,
        /// 種類
        kind: MonsterKind,
    },
    /// レベルが上がった
    LevelUp {
        /// 新しいレベル
        level: u8,
    },
    /// 拾った
    PickedUp {
        /// アイテム
        item: ItemNote,
    },
    /// 持ち物がいっぱいで拾えなかった
    InventoryFull {
        /// アイテム
        item: ItemNote,
    },
    /// 薬・巻物を使った
    Used {
        /// アイテム
        item: ItemNote,
    },
    /// 食べた
    Ate {
        /// アイテム
        item: ItemNote,
    },
    /// HP が回復した
    Healed {
        /// 回復量
        amount: i32,
    },
    /// ちからが変わった
    StrengthChanged {
        /// 新しいちから
        strength: u8,
    },
    /// プレイヤーが眠った
    FellAsleep,
    /// プレイヤーが起きた
    Woke,
    /// 種類を識別した
    Identified {
        /// 種類
        kind: ItemKind,
        /// その種類の見た目の番号
        look: u8,
    },
    /// 識別するものがなかった
    NothingToIdentify,
    /// 地図が明らかになった
    MapRevealed,
    /// 敵を眠らせた
    Slept {
        /// 眠った敵
        ids: Vec<u32>,
    },
    /// 装備が強化された
    Blessed,
    /// 杖が当たった
    Zapped {
        /// 杖(振った後)
        item: ItemNote,
        /// 当たった敵
        target: Actor,
    },
    /// 杖の回数が 0
    ZapEmpty {
        /// 杖
        item: ItemNote,
    },
    /// 杖が当たらなかった
    ZapMissed {
        /// 杖(振った後)
        item: ItemNote,
    },
    /// 投げた
    Thrown {
        /// アイテム
        item: ItemNote,
    },
    /// 投げた物が外れた
    ThrowMissed {
        /// アイテム
        item: ItemNote,
    },
    /// 投げた薬が敵に効いた
    PotionHit {
        /// 薬
        item: ItemNote,
        /// 当たった敵
        target: Actor,
    },
    /// 足元に置いた
    Dropped {
        /// アイテム
        item: ItemNote,
    },
    /// 落ちる場所がなく消えた
    Lost {
        /// アイテム
        item: ItemNote,
    },
    /// 装備した
    Equipped {
        /// アイテム
        item: ItemNote,
    },
    /// 外した
    Unequipped {
        /// アイテム
        item: ItemNote,
    },
    /// 盗まれた
    Stolen {
        /// 盗んだ敵
        by: Actor,
        /// アイテム
        item: ItemNote,
    },
    /// 敵がワープした(行き先を含むので審判のみ)
    Warped {
        /// 番号
        id: u32,
        /// 行き先
        to: Pos,
    },
    /// 罠が発動した
    TrapTriggered {
        /// 種類
        kind: TrapKind,
    },
    /// 巣が起きた
    DenAwakened,
    /// 腹ぐあいが 20 になった
    Hungry,
    /// 腹ぐあいが 0 になった
    Starving,
    /// 敵が湧いた(審判のみ)
    Spawned {
        /// 番号
        id: u32,
        /// 種類
        kind: MonsterKind,
        /// 位置
        at: Pos,
    },
    /// 仕込み
    Arranged {
        /// 内容
        what: Arrangement,
    },
    /// クリアした
    Cleared {
        /// ターン
        turn: u32,
        /// レベル
        level: u8,
    },
    /// 死んだ
    Died {
        /// 死因
        by: Cause,
    },
    /// 無効な操作
    Ignored {
        /// 理由
        reason: Ignore,
    },
}

impl Event {
    /// アイテムを載せたイベントの、そのアイテム(`ItemNote`)。
    fn note_mut(&mut self) -> Option<&mut ItemNote> {
        match self {
            Event::PickedUp { item }
            | Event::InventoryFull { item }
            | Event::Used { item }
            | Event::Ate { item }
            | Event::Zapped { item, .. }
            | Event::ZapEmpty { item }
            | Event::ZapMissed { item }
            | Event::Thrown { item }
            | Event::ThrowMissed { item }
            | Event::PotionHit { item, .. }
            | Event::Dropped { item }
            | Event::Lost { item }
            | Event::Equipped { item }
            | Event::Unequipped { item }
            | Event::Stolen { item, .. } => Some(item),
            _ => None,
        }
    }
}

/// 役割(プレイヤー)の見え方(6 章)。`_` の腕を書かない(付け忘れをコンパイルエラーにする)。
///
/// 攻撃(`Attacked` / `Missed`)の公開範囲は「視界」だが、delve では攻撃は必ずプレイヤーが
/// した・されたものなので、常に全員になる。仕込み(`Arranged`)は、
/// 仕込みのコマンドから出るので外周が審判だけにする。
impl omochabox::Visibility for rules::Rules {
    type Role = Role;

    fn roles(_: &Dungeon) -> Vec<Role> {
        vec![Role::Player]
    }

    fn event_scope(event: &Event) -> omochabox::Scope<Role, Event> {
        use omochabox::Scope;
        match event {
            Event::Started { .. }
            | Event::Arrived { .. }
            | Event::Moved { .. }
            | Event::Waited
            | Event::Attacked { .. }
            | Event::Missed { .. }
            | Event::Shot { .. }
            | Event::Breathed { .. }
            | Event::Killed { .. }
            | Event::LevelUp { .. }
            | Event::Healed { .. }
            | Event::StrengthChanged { .. }
            | Event::FellAsleep
            | Event::Woke
            | Event::Identified { .. }
            | Event::NothingToIdentify
            | Event::MapRevealed
            | Event::Slept { .. }
            | Event::Blessed
            | Event::TrapTriggered { .. }
            | Event::DenAwakened
            | Event::Hungry
            | Event::Starving
            | Event::Arranged { .. }
            | Event::Cleared { .. }
            | Event::Died { .. }
            | Event::Ignored { .. } => Scope::All,
            // 未識別のアイテムは、本当の種類を伏せる(R-071)
            Event::PickedUp { .. }
            | Event::InventoryFull { .. }
            | Event::Used { .. }
            | Event::Ate { .. }
            | Event::Zapped { .. }
            | Event::ZapEmpty { .. }
            | Event::ZapMissed { .. }
            | Event::Thrown { .. }
            | Event::ThrowMissed { .. }
            | Event::PotionHit { .. }
            | Event::Dropped { .. }
            | Event::Lost { .. }
            | Event::Equipped { .. }
            | Event::Unequipped { .. }
            | Event::Stolen { .. } => {
                let mut others = event.clone();
                match others.note_mut() {
                    Some(note) if !note.known => {
                        note.item = None;
                        Scope::Redacted {
                            full: Vec::new(),
                            others,
                        }
                    }
                    _ => Scope::All,
                }
            }
            Event::Warped { .. } | Event::Spawned { .. } => Scope::Only(Vec::new()),
        }
    }
}

// ---------------------------------------------------------------------------
// ダンジョン(集約)
// ---------------------------------------------------------------------------

/// 識別の表の大きさ(薬4・巻物4・杖3)。
const LOOK_SLOTS: usize = 11;

/// レベル n + 1 に上がる経験値の累計(n = 1〜19)。K-16。
const LEVEL_EXP: [u32; 19] = [
    10, 25, 45, 70, 100, 140, 190, 250, 320, 400, 500, 620, 760, 920, 1100, 1300, 1520, 1760, 2020,
];

/// ダンジョン(集約)。項目は公開しない。読むときは `view` かメソッドを使う。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Dungeon {
    started: bool,
    finished: Option<Finish>,
    seed: u64,
    play: Rng,
    floor: u8,
    turn: u32,
    map: Map<Tile>,
    rooms: Vec<Room>,
    stairs: Pos,
    player: Player,
    monsters: Vec<Monster>,
    items: Vec<(Pos, Item)>,
    traps: Vec<Trap>,
    den: Option<(usize, bool)>,
    memory: Map<bool>,
    map_revealed: bool,
    looks: [u8; LOOK_SLOTS],
    identified: [bool; LOOK_SLOTS],
    next_id: u32,
}

/// 1コマンドの結果。
pub type Outcome = omochabox::Outcome<Dungeon, Event>;

type Act = Result<(), Ignore>;

impl Dungeon {
    // --- 読み取り(テスト・遊び手・表示用) ---

    /// 開始したか。
    pub fn is_started(&self) -> bool {
        self.started
    }

    /// 終わり方(終了していなければ None)。
    pub fn finished(&self) -> Option<Finish> {
        self.finished
    }

    /// 今の階(開始前は 0)。
    pub fn floor(&self) -> u8 {
        self.floor
    }

    /// 今のターン。
    pub fn turn(&self) -> u32 {
        self.turn
    }

    /// 地形・敵の配置と種類・床のアイテム・罠の要約(I-11 の比較用。敵の番号は含めない)。
    pub fn layout(&self) -> String {
        let map: String = self.map.iter().map(|t| t.glyph()).collect();
        let monsters: Vec<String> = self
            .monsters
            .iter()
            .map(|m| format!("{}@{}", m.kind, m.pos))
            .collect();
        let items: Vec<String> = self
            .items
            .iter()
            .map(|(p, i)| format!("{}@{p}", i.true_name()))
            .collect();
        let traps: Vec<String> = self
            .traps
            .iter()
            .map(|t| format!("{}@{}", t.kind, t.pos))
            .collect();
        format!(
            "{map}\n{}\n{}\n{}\nstairs={} start={}",
            monsters.join(" "),
            items.join(" "),
            traps.join(" "),
            self.stairs,
            self.player.pos
        )
    }

    // --- 地形の問い合わせ ---

    fn tile(&self, p: Pos) -> Tile {
        if p.inside() {
            self.map[p]
        } else {
            Tile::Wall
        }
    }

    fn walkable(&self, p: Pos) -> bool {
        self.tile(p) != Tile::Wall
    }

    /// R-021 角抜け禁止を満たすか。
    fn corner_ok(&self, from: Pos, d: Dir) -> bool {
        if !d.diagonal() {
            return true;
        }
        let (dx, dy) = d.delta();
        self.walkable(Pos::new(from.x + dx, from.y)) && self.walkable(Pos::new(from.x, from.y + dy))
    }

    fn monster_at(&self, p: Pos) -> Option<usize> {
        self.monsters.iter().position(|m| m.pos == p)
    }

    fn occupied(&self, p: Pos) -> bool {
        self.player.pos == p || self.monster_at(p).is_some()
    }

    /// R-022 通れるマス。
    fn passable(&self, from: Pos, d: Dir) -> bool {
        let t = from.step(d);
        self.walkable(t) && !self.occupied(t) && self.corner_ok(from, d)
    }

    fn room_of(&self, p: Pos) -> Option<usize> {
        self.rooms.iter().position(|r| r.belongs(p))
    }

    /// R-110 視界: `from` から `target` が見えるか。
    pub(crate) fn sees(&self, from: Pos, target: Pos) -> bool {
        if from.dist(target) <= 1 {
            return true;
        }
        match self.room_of(from) {
            Some(r) => self.rooms[r].outer_contains(target),
            None => false,
        }
    }

    /// R-110 視界のマスの一覧。
    fn sight_cells(&self, from: Pos) -> Vec<Pos> {
        let mut cells: Vec<Pos> = Vec::new();
        if let Some(r) = self.room_of(from) {
            let room = &self.rooms[r];
            for y in room.y - 1..=room.y + room.h {
                for x in room.x - 1..=room.x + room.w {
                    cells.push(Pos::new(x, y));
                }
            }
        }
        for dy in -1..=1 {
            for dx in -1..=1 {
                cells.push(Pos::new(from.x + dx, from.y + dy));
            }
        }
        cells.retain(|p| p.inside());
        cells
    }

    /// R-111 記憶の更新。
    fn remember(&mut self) {
        for p in self.sight_cells(self.player.pos) {
            self.memory[p] = true;
        }
    }

    // --- 識別 ---

    fn is_identified(&self, kind: ItemKind) -> bool {
        kind.look_slot().is_none_or(|(_, s)| self.identified[s])
    }

    fn look_of(&self, kind: ItemKind) -> u8 {
        kind.look_slot().map_or(0, |(_, s)| self.looks[s])
    }

    fn note(&self, item: Item) -> ItemNote {
        ItemNote {
            item: Some(item),
            category: item.category(),
            known: self.is_identified(item.kind),
            look: self.look_of(item.kind),
        }
    }

    /// R-072 識別。
    fn identify(&mut self, kind: ItemKind, ev: &mut Vec<Event>) {
        if let Some((_, s)) = kind.look_slot() {
            if !self.identified[s] {
                self.identified[s] = true;
                ev.push(Event::Identified {
                    kind,
                    look: self.looks[s],
                });
            }
        }
    }

    // --- 装備 ---

    fn equipped(&self, cat: Category) -> Option<Item> {
        self.player
            .inventory
            .iter()
            .copied()
            .find(|i| i.equipped && i.category() == cat)
    }

    fn gear_value(&self, cat: Category) -> i32 {
        self.equipped(cat)
            .map_or(0, |i| i.kind.def().value + i.plus as i32)
    }

    // --- 開始と階 ---

    /// R-001 開始。
    fn begin(&mut self, seed: u64, ev: &mut Vec<Event>) {
        self.started = true;
        self.seed = seed;
        self.play = Rng::new(seed);
        // R-070 見た目の割り当て(見た目用の乱数。状態に持たない)
        let mut ident = Rng::new(seed ^ 0x5851_F42D_4C95_7F2D);
        let mut potions = [0u8, 1, 2, 3];
        let mut scrolls = [0u8, 1, 2, 3];
        let mut staffs = [0u8, 1, 2];
        ident.shuffle(&mut potions);
        ident.shuffle(&mut scrolls);
        ident.shuffle(&mut staffs);
        self.looks[..4].copy_from_slice(&potions);
        self.looks[4..8].copy_from_slice(&scrolls);
        self.looks[8..].copy_from_slice(&staffs);
        self.identified = [false; LOOK_SLOTS];
        self.player = Player::default();
        self.next_id = 1;
        ev.push(Event::Started { seed });
        self.enter(1, ev);
    }

    /// R-020 階に入る。
    fn enter(&mut self, floor: u8, ev: &mut Vec<Event>) {
        let level = gen::generate(self.seed, floor, self.next_id);
        self.floor = floor;
        self.map = level.map;
        self.rooms = level.rooms;
        self.stairs = level.stairs;
        self.items = level.items;
        self.traps = level.traps;
        self.monsters = level.monsters;
        self.den = level.den;
        self.next_id = level.next_id;
        self.player.pos = level.start;
        self.memory = Map::filled(false);
        self.map_revealed = false;
        self.remember();
        ev.push(Event::Arrived { floor });
    }

    // --- 終了 ---

    /// R-076 / R-100 プレイヤーにダメージ。倒れたら終了する。
    fn hurt_player(&mut self, damage: i32, by: Cause, ev: &mut Vec<Event>) {
        self.player.hp -= damage;
        if self.player.hp <= 0 {
            self.player.hp = 0;
            self.finished = Some(Finish::Dead {
                floor: self.floor,
                turn: self.turn,
                by,
            });
            ev.push(Event::Died { by });
        }
    }

    fn dead(&self) -> bool {
        self.finished.is_some()
    }

    // --- 経験値 ---

    /// K-16 経験値とレベル。
    fn gain_exp(&mut self, exp: u32, ev: &mut Vec<Event>) {
        self.player.exp += exp;
        while self.player.level < 20 && self.player.exp >= LEVEL_EXP[self.player.level as usize - 1]
        {
            self.player.level += 1;
            self.player.max_hp = (self.player.max_hp + 6).min(999);
            self.player.hp = (self.player.hp + 6).min(self.player.max_hp);
            ev.push(Event::LevelUp {
                level: self.player.level,
            });
        }
    }

    // --- 敵へのダメージ ---

    fn actor(&self, i: usize) -> Actor {
        Actor::Monster {
            id: self.monsters[i].id,
            kind: self.monsters[i].kind,
        }
    }

    /// 敵を起こして、プレイヤーに気づかせる(K-11・R-064)。
    fn rouse(&mut self, i: usize) {
        let pp = self.player.pos;
        let m = &mut self.monsters[i];
        m.sleep = Sleep::None;
        m.aware = true;
        m.last_seen = Some(pp);
    }

    /// プレイヤーが原因のダメージ。倒れたら R-075。
    fn hurt_monster(&mut self, i: usize, damage: i32, ev: &mut Vec<Event>) {
        self.monsters[i].hp -= damage;
        if self.monsters[i].hp <= 0 {
            let m = self.monsters.remove(i);
            ev.push(Event::Killed {
                id: m.id,
                kind: m.kind,
            });
            if let Some(item) = m.carried {
                self.land(m.pos, item, ev);
            }
            self.gain_exp(m.kind.def().exp, ev);
        }
    }

    /// K-11 プレイヤーの攻撃。
    fn player_attack(&mut self, i: usize, ev: &mut Vec<Event>) {
        let target = self.actor(i);
        if self.play.percent(95) {
            let r = 14 + data::int(&mut self.play, 5);
            let a = self.player.strength as i32
                + self.gear_value(Category::Weapon)
                + (self.player.level as i32 - 1);
            let damage = (a * r / 16 - self.monsters[i].kind.def().defense).max(1);
            self.rouse(i);
            ev.push(Event::Attacked {
                by: Actor::Player,
                target,
                damage,
            });
            self.hurt_monster(i, damage, ev);
        } else {
            ev.push(Event::Missed {
                by: Actor::Player,
                target,
            });
        }
    }

    // --- 床のアイテム ---

    fn item_at(&self, p: Pos) -> Option<usize> {
        self.items.iter().position(|(q, _)| *q == p)
    }

    fn can_land(&self, p: Pos) -> bool {
        p.inside() && self.walkable(p) && self.tile(p) != Tile::Stairs && self.item_at(p).is_none()
    }

    /// R-069 落とす場所。
    fn land(&mut self, at: Pos, item: Item, ev: &mut Vec<Event>) {
        let mut item = item;
        item.equipped = false;
        if self.can_land(at) {
            self.items.push((at, item));
            return;
        }
        let mut cand: Vec<(i32, i32, i32)> = Vec::new();
        for dy in -3..=3 {
            for dx in -3..=3 {
                let p = Pos::new(at.x + dx, at.y + dy);
                let d = at.dist(p);
                if d >= 1 && self.can_land(p) {
                    cand.push((d, p.y, p.x));
                }
            }
        }
        cand.sort();
        match cand.first() {
            Some(&(_, y, x)) => self.items.push((Pos::new(x, y), item)),
            None => ev.push(Event::Lost {
                item: self.note(item),
            }),
        }
    }

    // --- 持ち物の番号 ---

    fn slot(&self, slot: u8) -> Result<usize, Ignore> {
        let i = slot as usize;
        if (1..=self.player.inventory.len()).contains(&i) {
            Ok(i - 1)
        } else {
            Err(Ignore::NoItem)
        }
    }
}

// ---------------------------------------------------------------------------
// プレイヤーの行動(5.3・5.6)
// ---------------------------------------------------------------------------

impl Dungeon {
    /// R-030 移動。
    fn act_move(&mut self, d: Dir, ev: &mut Vec<Event>) -> Act {
        let from = self.player.pos;
        let t = from.step(d);
        if let Some(i) = self.monster_at(t) {
            if self.corner_ok(from, d) {
                self.player_attack(i, ev);
                return Ok(());
            }
        }
        if !self.passable(from, d) {
            return Err(Ignore::Blocked);
        }
        self.player.pos = t;
        ev.push(Event::Moved { to: t });
        // R-031 拾う
        if let Some(k) = self.item_at(t) {
            let item = self.items[k].1;
            if self.player.inventory.len() < MAX_INVENTORY {
                self.items.remove(k);
                self.player.inventory.push(item);
                ev.push(Event::PickedUp {
                    item: self.note(item),
                });
            } else {
                ev.push(Event::InventoryFull {
                    item: self.note(item),
                });
            }
        }
        // R-032 罠を踏む
        if let Some(k) = self.traps.iter().position(|tr| tr.pos == t) {
            self.traps[k].known = true;
            let kind = self.traps[k].kind;
            self.spring(kind, ev);
            if self.dead() {
                return Ok(());
            }
        }
        // R-033 巣が起きる
        if let Some((r, true)) = self.den {
            if self.player.pos == t && self.rooms[r].belongs(t) {
                let pp = self.player.pos;
                for m in &mut self.monsters {
                    if m.sleep == Sleep::Den {
                        m.sleep = Sleep::None;
                        m.aware = true;
                        m.last_seen = Some(pp);
                    }
                }
                self.den = Some((r, false));
                ev.push(Event::DenAwakened);
            }
        }
        Ok(())
    }

    /// R-080 罠の効果。
    fn spring(&mut self, kind: TrapKind, ev: &mut Vec<Event>) {
        ev.push(Event::TrapTriggered { kind });
        match kind {
            TrapKind::Pit => {
                self.hurt_player(5, Cause::Pit, ev);
                if !self.dead() && self.floor < LAST_FLOOR {
                    self.enter(self.floor + 1, ev);
                }
            }
            TrapKind::Arrow => {
                self.player.strength = self.player.strength.saturating_sub(1).max(1);
                ev.push(Event::StrengthChanged {
                    strength: self.player.strength,
                });
                self.hurt_player(3, Cause::Arrow, ev);
            }
            TrapKind::Gas => {
                self.player.sleep = 5;
                ev.push(Event::FellAsleep);
            }
        }
    }

    /// R-034 降りる。
    fn act_descend(&mut self, ev: &mut Vec<Event>) -> Act {
        if self.tile(self.player.pos) != Tile::Stairs {
            return Err(Ignore::NotOnStairs);
        }
        if self.floor >= LAST_FLOOR {
            let finish = Finish::Clear {
                turn: self.turn,
                level: self.player.level,
            };
            self.finished = Some(finish);
            ev.push(Event::Cleared {
                turn: self.turn,
                level: self.player.level,
            });
        } else {
            self.enter(self.floor + 1, ev);
        }
        Ok(())
    }

    /// R-060 使う。
    fn act_use(&mut self, slot: u8, ev: &mut Vec<Event>) -> Act {
        let i = self.slot(slot)?;
        let item = self.player.inventory[i];
        match item.category() {
            Category::Staff => return Err(Ignore::UseZap),
            Category::Weapon | Category::Shield => return Err(Ignore::UseEquip),
            Category::Stone => return Err(Ignore::CannotUse),
            Category::Potion | Category::Scroll | Category::Food => {}
        }
        let note = self.note(item);
        self.player.inventory.remove(i);
        match item.category() {
            Category::Potion => {
                ev.push(Event::Used { item: note });
                self.potion_on_player(item.kind, ev);
                if !self.dead() {
                    self.identify(item.kind, ev);
                }
            }
            Category::Scroll => {
                ev.push(Event::Used { item: note });
                self.read(item.kind, ev);
                self.identify(item.kind, ev);
            }
            _ => {
                ev.push(Event::Ate { item: note });
                self.player.satiety = if item.kind == ItemKind::Ration {
                    100
                } else {
                    (self.player.satiety + 50).min(100)
                };
            }
        }
        Ok(())
    }

    /// R-061 薬の効果(プレイヤー)。
    fn potion_on_player(&mut self, kind: ItemKind, ev: &mut Vec<Event>) {
        let p = &mut self.player;
        match kind {
            ItemKind::Heal => {
                let amount = if p.hp == p.max_hp {
                    p.max_hp = (p.max_hp + 1).min(999);
                    p.hp = (p.hp + 1).min(p.max_hp);
                    1
                } else {
                    let a = 25.min(p.max_hp - p.hp);
                    p.hp += a;
                    a
                };
                ev.push(Event::Healed { amount });
            }
            ItemKind::Power => {
                p.strength = (p.strength + 1).min(99);
                ev.push(Event::StrengthChanged {
                    strength: p.strength,
                });
            }
            ItemKind::Poison => {
                p.strength = p.strength.saturating_sub(1).max(1);
                ev.push(Event::StrengthChanged {
                    strength: p.strength,
                });
                self.hurt_player(5, Cause::Poison, ev);
            }
            _ => {
                p.sleep = 5;
                ev.push(Event::FellAsleep);
            }
        }
    }

    /// R-062 巻物の効果。
    fn read(&mut self, kind: ItemKind, ev: &mut Vec<Event>) {
        match kind {
            ItemKind::Identify => {
                let target = self
                    .player
                    .inventory
                    .iter()
                    .map(|i| i.kind)
                    .find(|&k| !self.is_identified(k));
                match target {
                    Some(k) => self.identify(k, ev),
                    None => ev.push(Event::NothingToIdentify),
                }
            }
            ItemKind::Map => {
                self.map_revealed = true;
                self.memory.iter_mut().for_each(|m| *m = true);
                self.traps.iter_mut().for_each(|t| t.known = true);
                ev.push(Event::MapRevealed);
            }
            ItemKind::Slumber => {
                let pp = self.player.pos;
                let mut ids = Vec::new();
                for k in 0..self.monsters.len() {
                    let (pos, sleep) = (self.monsters[k].pos, self.monsters[k].sleep);
                    if sleep != Sleep::Den && self.sees(pp, pos) {
                        self.monsters[k].sleep = Sleep::Turns(10);
                        ids.push(self.monsters[k].id);
                    }
                }
                ev.push(Event::Slept { ids });
            }
            _ => {
                let mut any = false;
                for it in &mut self.player.inventory {
                    if it.equipped {
                        it.plus = (it.plus + 1).min(99);
                        any = true;
                    }
                }
                if any {
                    ev.push(Event::Blessed);
                }
            }
        }
    }

    /// R-063 飛ぶ線。(止まった所, 当たった敵の添字)
    fn fly(&self, d: Dir) -> (Pos, Option<usize>) {
        let mut cur = self.player.pos;
        for _ in 0..10 {
            let next = cur.step(d);
            if !self.walkable(next) || !self.corner_ok(cur, d) {
                return (cur, None);
            }
            cur = next;
            if let Some(i) = self.monster_at(cur) {
                return (cur, Some(i));
            }
        }
        (cur, None)
    }

    /// R-064 振る。
    fn act_zap(&mut self, slot: u8, d: Dir, ev: &mut Vec<Event>) -> Act {
        let s = self.slot(slot)?;
        let staff = self.player.inventory[s];
        if staff.category() != Category::Staff {
            return Err(Ignore::NotStaff);
        }
        if staff.charges == 0 {
            ev.push(Event::ZapEmpty {
                item: self.note(staff),
            });
            return Ok(());
        }
        self.player.inventory[s].charges -= 1;
        let staff = self.player.inventory[s];
        let (_, hit) = self.fly(d);
        let Some(i) = hit else {
            ev.push(Event::ZapMissed {
                item: self.note(staff),
            });
            return Ok(());
        };
        self.rouse(i);
        let target = self.actor(i);
        // 識別は効果の後(当てて識別)。イベントの名前は振った時点の識別で出す
        ev.push(Event::Zapped {
            item: self.note(staff),
            target,
        });
        match staff.kind {
            ItemKind::Blow => {
                let mut moved = 0;
                while moved < 10 && self.passable(self.monsters[i].pos, d) {
                    let p = self.monsters[i].pos.step(d);
                    self.monsters[i].pos = p;
                    moved += 1;
                }
                if moved < 10 {
                    ev.push(Event::Attacked {
                        by: Actor::Player,
                        target,
                        damage: 5,
                    });
                    self.hurt_monster(i, 5, ev);
                }
            }
            ItemKind::Slow => {
                self.monsters[i].speed = self.monsters[i].speed.slower();
            }
            _ => {
                std::mem::swap(&mut self.player.pos, &mut self.monsters[i].pos);
            }
        }
        self.identify(staff.kind, ev);
        Ok(())
    }

    /// R-065 投げる。
    fn act_throw(&mut self, slot: u8, d: Dir, ev: &mut Vec<Event>) -> Act {
        let s = self.slot(slot)?;
        let item = self.player.inventory[s];
        if item.equipped {
            return Err(Ignore::Equipped);
        }
        self.player.inventory.remove(s);
        let note = self.note(item);
        ev.push(Event::Thrown { item: note });
        let (stop, hit) = self.fly(d);
        let mut consumed = false;
        if let Some(i) = hit {
            if self.play.percent(90) {
                let target = self.actor(i);
                let pp = self.player.pos;
                self.monsters[i].aware = true;
                self.monsters[i].last_seen = Some(pp);
                if item.category() == Category::Potion {
                    consumed = true;
                    ev.push(Event::PotionHit { item: note, target });
                    self.potion_on_monster(i, item.kind, ev);
                } else {
                    let damage = if item.kind == ItemKind::Stone { 4 } else { 1 };
                    ev.push(Event::Attacked {
                        by: Actor::Player,
                        target,
                        damage,
                    });
                    self.hurt_monster(i, damage, ev);
                }
            } else {
                ev.push(Event::ThrowMissed { item: note });
            }
        }
        if !consumed {
            self.land(stop, item, ev);
        }
        Ok(())
    }

    /// R-066 薬の効果(敵)。
    fn potion_on_monster(&mut self, i: usize, kind: ItemKind, ev: &mut Vec<Event>) {
        match kind {
            ItemKind::Heal => {
                let max = self.monsters[i].kind.def().hp;
                self.monsters[i].hp = (self.monsters[i].hp + 25).min(max);
            }
            ItemKind::Poison => {
                let target = self.actor(i);
                ev.push(Event::Attacked {
                    by: Actor::Player,
                    target,
                    damage: 5,
                });
                self.hurt_monster(i, 5, ev);
            }
            ItemKind::Drowse => self.monsters[i].sleep = Sleep::Turns(10),
            _ => {}
        }
    }

    /// R-067 置く。
    fn act_drop(&mut self, slot: u8, ev: &mut Vec<Event>) -> Act {
        let s = self.slot(slot)?;
        let p = self.player.pos;
        if self.item_at(p).is_some() || self.tile(p) == Tile::Stairs {
            return Err(Ignore::Occupied);
        }
        let mut item = self.player.inventory.remove(s);
        item.equipped = false;
        self.items.push((p, item));
        ev.push(Event::Dropped {
            item: self.note(item),
        });
        Ok(())
    }

    /// R-068 装備。
    fn act_equip(&mut self, slot: u8, ev: &mut Vec<Event>) -> Act {
        let s = self.slot(slot)?;
        let item = self.player.inventory[s];
        let cat = item.category();
        if !matches!(cat, Category::Weapon | Category::Shield) {
            return Err(Ignore::NotEquipment);
        }
        if item.equipped {
            self.player.inventory[s].equipped = false;
            ev.push(Event::Unequipped {
                item: self.note(self.player.inventory[s]),
            });
            return Ok(());
        }
        for k in 0..self.player.inventory.len() {
            let other = self.player.inventory[k];
            if other.equipped && other.category() == cat {
                self.player.inventory[k].equipped = false;
                ev.push(Event::Unequipped {
                    item: self.note(self.player.inventory[k]),
                });
            }
        }
        self.player.inventory[s].equipped = true;
        ev.push(Event::Equipped {
            item: self.note(self.player.inventory[s]),
        });
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 時間の進み方(5.4・5.5)
// ---------------------------------------------------------------------------

/// R-044 の歩き方。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Toward,
    Away,
}

impl Dungeon {
    /// R-040 次に入力できるまで。
    fn pass_time(&mut self, ev: &mut Vec<Event>) {
        loop {
            self.enemy_phase(ev);
            if self.dead() {
                break;
            }
            self.end_turn(ev);
            if self.dead() || self.player.sleep == 0 {
                break;
            }
        }
        self.remember();
    }

    fn index_of(&self, id: u32) -> Option<usize> {
        self.monsters.iter().position(|m| m.id == id)
    }

    /// R-041 敵の段。
    fn enemy_phase(&mut self, ev: &mut Vec<Event>) {
        let t = self.turn;
        let ids: Vec<u32> = self.monsters.iter().map(|m| m.id).collect();
        for second in [false, true] {
            for &id in &ids {
                if self.dead() {
                    return;
                }
                let Some(i) = self.index_of(id) else {
                    continue; // 段の途中で倒れた
                };
                let m = &self.monsters[i];
                let can = m.sleep == Sleep::None
                    && (m.speed != Speed::Slow || t.is_multiple_of(2))
                    && (!second || m.speed == Speed::Fast);
                if can {
                    self.monster_act(i, ev);
                }
            }
        }
    }

    /// 隣のマスへの方向。
    fn dir_to(from: Pos, to: Pos) -> Option<Dir> {
        Dir::ALL.iter().copied().find(|&d| from.step(d) == to)
    }

    /// プレイヤーが直線上にいれば距離を返す(R-042 の 2・3)。
    fn line_to_player(&self, from: Pos) -> Option<i32> {
        let pp = self.player.pos;
        for d in Dir::ALL {
            let mut cur = from;
            for k in 1..=6 {
                if !self.corner_ok(cur, d) {
                    break;
                }
                let next = cur.step(d);
                if next == pp {
                    return Some(k);
                }
                if !self.walkable(next) || self.monster_at(next).is_some() {
                    break;
                }
                cur = next;
            }
        }
        None
    }

    /// R-042 敵の行動。
    fn monster_act(&mut self, i: usize, ev: &mut Vec<Event>) {
        let pp = self.player.pos;
        // 0. 気づく
        if self.sees(self.monsters[i].pos, pp) {
            self.monsters[i].aware = true;
            self.monsters[i].last_seen = Some(pp);
        }
        let m = self.monsters[i].clone();
        let me = self.actor(i);
        // 1. 逃げる
        if m.kind == MonsterKind::Thief && m.carried.is_some() {
            self.walk(i, pp, Way::Away);
            return;
        }
        // 2. 射撃
        if m.kind == MonsterKind::Archer && m.aware {
            if let Some(k) = self.line_to_player(m.pos) {
                if (2..=6).contains(&k) {
                    if self.play.percent(80) {
                        let damage = self.enemy_damage(m.kind);
                        ev.push(Event::Shot {
                            by: me,
                            hit: true,
                            damage,
                        });
                        self.hurt_player(damage, Cause::Monster(m.kind), ev);
                    } else {
                        ev.push(Event::Shot {
                            by: me,
                            hit: false,
                            damage: 0,
                        });
                    }
                    return;
                }
            }
        }
        // 3. ブレス
        if m.kind == MonsterKind::Drake && m.aware {
            if let Some(k) = self.line_to_player(m.pos) {
                if (1..=6).contains(&k) && self.play.percent(30) {
                    ev.push(Event::Breathed { by: me, damage: 15 });
                    self.hurt_player(15, Cause::Monster(m.kind), ev);
                    return;
                }
            }
        }
        // 4. 攻撃
        if m.pos.dist(pp) == 1 {
            if let Some(d) = Self::dir_to(m.pos, pp) {
                if self.corner_ok(m.pos, d) {
                    let has_loot = self.player.inventory.iter().any(|it| !it.equipped);
                    if m.kind == MonsterKind::Thief && has_loot {
                        self.steal(i, ev);
                    } else {
                        self.enemy_attack(i, ev);
                    }
                    return;
                }
            }
        }
        // 5. ふらつき
        if m.kind == MonsterKind::Bat && self.play.percent(50) {
            let d = Dir::ALL[self.play.index(8)];
            if self.passable(m.pos, d) {
                self.monsters[i].pos = m.pos.step(d);
            }
            return;
        }
        // 6. 追跡
        if m.aware {
            if let Some(target) = m.last_seen {
                self.walk(i, target, Way::Toward);
                let now = self.monsters[i].pos;
                if now == target && !self.sees(now, self.player.pos) {
                    self.monsters[i].aware = false;
                    self.monsters[i].last_seen = None;
                }
                return;
            }
        }
        // 7. 徘徊
        if self.rooms.is_empty() {
            return;
        }
        let need = match m.wander {
            None => true,
            Some(r) => m.pos == self.rooms[r].center(),
        };
        if need {
            let r = self.play.index(self.rooms.len());
            self.monsters[i].wander = Some(r);
        }
        let r = self.monsters[i].wander.unwrap_or(0);
        let center = self.rooms[r].center();
        if !self.walk(i, center, Way::Toward) {
            self.monsters[i].wander = None;
        }
    }

    /// K-12 の式(射撃と共通)。
    fn enemy_damage(&mut self, kind: MonsterKind) -> i32 {
        let r = 14 + data::int(&mut self.play, 5);
        let d = self.gear_value(Category::Shield);
        (kind.def().attack * r / 16 - d).max(1)
    }

    /// K-12 敵の攻撃。
    fn enemy_attack(&mut self, i: usize, ev: &mut Vec<Event>) {
        let kind = self.monsters[i].kind;
        let me = self.actor(i);
        if self.play.percent(kind.def().hit) {
            let damage = self.enemy_damage(kind);
            ev.push(Event::Attacked {
                by: me,
                target: Actor::Player,
                damage,
            });
            self.hurt_player(damage, Cause::Monster(kind), ev);
        } else {
            ev.push(Event::Missed {
                by: me,
                target: Actor::Player,
            });
        }
    }

    /// R-043 盗む。
    fn steal(&mut self, i: usize, ev: &mut Vec<Event>) {
        let loot: Vec<usize> = (0..self.player.inventory.len())
            .filter(|&k| !self.player.inventory[k].equipped)
            .collect();
        let k = loot[self.play.index(loot.len())];
        let item = self.player.inventory.remove(k);
        self.monsters[i].carried = Some(item);
        ev.push(Event::Stolen {
            by: self.actor(i),
            item: self.note(item),
        });
        for _ in 0..10 {
            let n = self.rooms.len();
            let r = self.play.index(n);
            let room = &self.rooms[r];
            let (x, y, w, h) = (room.x, room.y, room.w, room.h);
            let p = Pos::new(
                x + data::int(&mut self.play, w),
                y + data::int(&mut self.play, h),
            );
            if !self.occupied(p) && self.tile(p) != Tile::Stairs {
                self.monsters[i].pos = p;
                ev.push(Event::Warped {
                    id: self.monsters[i].id,
                    to: p,
                });
                break;
            }
        }
    }

    /// R-044 1歩。動いたら真。
    fn walk(&mut self, i: usize, target: Pos, way: Way) -> bool {
        let dist = self.distances(target);
        let cur = self.monsters[i].pos;
        let d0 = dist[cur];
        let mut best: Option<(Dir, u32)> = None;
        for d in Dir::ALL {
            if !self.passable(cur, d) {
                continue;
            }
            let v = dist[cur.step(d)];
            let better = match (way, best) {
                (Way::Toward, None) => v < d0,
                (Way::Toward, Some((_, b))) => v < b,
                (Way::Away, None) => v > d0 && v != u32::MAX,
                (Way::Away, Some((_, b))) => v > b && v != u32::MAX,
            };
            if better {
                best = Some((d, v));
            }
        }
        match best {
            Some((d, _)) => {
                self.monsters[i].pos = cur.step(d);
                true
            }
            None => false,
        }
    }

    /// 目標からの距離の地図(8方向・R-021、個体は無視)。届かないマスは `u32::MAX`。
    fn distances(&self, target: Pos) -> Map<u32> {
        let mut dist = Map::filled(u32::MAX);
        if !target.inside() {
            return dist;
        }
        dist[target] = 0;
        let mut queue = VecDeque::from([target]);
        while let Some(p) = queue.pop_front() {
            let dp = dist[p];
            for d in Dir::ALL {
                let q = p.step(d);
                if q.inside() && self.walkable(q) && self.corner_ok(p, d) && dist[q] == u32::MAX {
                    dist[q] = dp + 1;
                    queue.push_back(q);
                }
            }
        }
        dist
    }

    /// R-050 ターンの終わり。
    fn end_turn(&mut self, ev: &mut Vec<Event>) {
        self.turn += 1;
        let p = &mut self.player;
        if self.turn.is_multiple_of(10) && p.satiety > 0 {
            p.satiety -= 1;
            if p.satiety == 20 {
                ev.push(Event::Hungry);
            } else if p.satiety == 0 {
                ev.push(Event::Starving);
            }
        }
        if p.satiety == 0 {
            self.hurt_player(1, Cause::Hunger, ev);
            if self.dead() {
                return;
            }
        } else if p.hp < p.max_hp {
            // K-15 自然回復
            p.regen += p.max_hp as u32;
            if p.regen >= 150 {
                p.hp = (p.hp + (p.regen / 150) as i32).min(p.max_hp);
                p.regen %= 150;
            }
        } else {
            p.regen = 0;
        }
        let p = &mut self.player;
        if p.sleep > 0 {
            p.sleep -= 1;
            if p.sleep == 0 {
                ev.push(Event::Woke);
            }
        }
        for m in &mut self.monsters {
            if let Sleep::Turns(n) = m.sleep {
                m.sleep = if n <= 1 {
                    Sleep::None
                } else {
                    Sleep::Turns(n - 1)
                };
            }
        }
        self.spawn(ev);
    }

    /// R-051 湧く。
    fn spawn(&mut self, ev: &mut Vec<Event>) {
        if !self.turn.is_multiple_of(40) || self.monsters.len() >= 6 + self.floor as usize {
            return;
        }
        for _ in 0..10 {
            let r = self.play.index(self.rooms.len());
            let room = &self.rooms[r];
            let (x, y, w, h) = (room.x, room.y, room.w, room.h);
            let p = Pos::new(
                x + data::int(&mut self.play, w),
                y + data::int(&mut self.play, h),
            );
            if !self.occupied(p) && self.tile(p) != Tile::Stairs && !self.sees(self.player.pos, p) {
                let kind = roll_monster(&mut self.play, self.floor);
                let id = self.next_id;
                self.next_id += 1;
                self.monsters.push(Monster::new(id, kind, p));
                ev.push(Event::Spawned { id, kind, at: p });
                return;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 仕込み(5.9)
// ---------------------------------------------------------------------------

impl Dungeon {
    fn free_for_unit(&self, p: Pos) -> bool {
        p.inside() && self.walkable(p) && !self.occupied(p) && self.tile(p) != Tile::Stairs
    }

    fn arr_place(&mut self, kind: MonsterKind, x: u8, y: u8, ev: &mut Vec<Event>) -> Act {
        let p = Pos::new(x as i32, y as i32);
        if !self.free_for_unit(p) {
            return Err(Ignore::BadPosition);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.monsters.push(Monster::new(id, kind, p));
        ev.push(Event::Arranged {
            what: Arrangement::Place { kind, at: p, id },
        });
        Ok(())
    }

    fn arr_give(&mut self, kind: ItemKind, ev: &mut Vec<Event>) -> Act {
        if self.player.inventory.len() >= MAX_INVENTORY {
            return Err(Ignore::InventoryFull);
        }
        let mut item = Item::new(kind);
        item.charges = 3;
        self.player.inventory.push(item);
        ev.push(Event::Arranged {
            what: Arrangement::Give { kind },
        });
        Ok(())
    }

    fn arr_trap(&mut self, kind: TrapKind, x: u8, y: u8, ev: &mut Vec<Event>) -> Act {
        let p = Pos::new(x as i32, y as i32);
        let ok = p.inside()
            && self.walkable(p)
            && self.tile(p) != Tile::Stairs
            && self.traps.iter().all(|t| t.pos != p);
        if !ok {
            return Err(Ignore::BadPosition);
        }
        self.traps.push(Trap {
            pos: p,
            kind,
            known: false,
        });
        ev.push(Event::Arranged {
            what: Arrangement::Trap { kind, at: p },
        });
        Ok(())
    }

    fn arr_warp(&mut self, floor: u8, ev: &mut Vec<Event>) -> Act {
        if !(1..=LAST_FLOOR).contains(&floor) {
            return Err(Ignore::BadFloor);
        }
        ev.push(Event::Arranged {
            what: Arrangement::Warp { floor },
        });
        self.enter(floor, ev);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// コマンドの共通の外枠
// ---------------------------------------------------------------------------

/// コマンドの種類(受け付ける局面と時間)。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// start
    Start,
    /// 時間が進む行動
    Timed,
    /// 時間が進まない行動(descend)
    Untimed,
    /// 仕込み
    Arrange,
}

impl Dungeon {
    /// R-002 の判定・R-040 の時間・R-111 の記憶をまとめて行う。
    /// `act` は、失敗するときは状態を変えずに `Err` を返すこと。
    fn exec(
        mut self,
        kind: Kind,
        act: impl FnOnce(&mut Dungeon, &mut Vec<Event>) -> Act,
    ) -> Outcome {
        let mut ev = Vec::new();
        let gate = if self.finished.is_some() {
            Err(Ignore::Finished)
        } else if !self.started && kind != Kind::Start {
            Err(Ignore::NotStarted)
        } else if self.started && kind == Kind::Start {
            Err(Ignore::AlreadyStarted)
        } else {
            Ok(())
        };
        match gate.and_then(|()| act(&mut self, &mut ev)) {
            Err(reason) => ev.push(Event::Ignored { reason }),
            Ok(()) => match kind {
                Kind::Timed if !self.dead() => self.pass_time(&mut ev),
                Kind::Arrange => self.remember(),
                _ => {}
            },
        }
        Outcome {
            state: self,
            events: ev,
        }
    }
}

// ---------------------------------------------------------------------------
// ルール
// ---------------------------------------------------------------------------

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// R-001 開始。
    #[rule(command)]
    pub fn start(state: Dungeon, seed: u64) -> Outcome {
        state.exec(Kind::Start, |d, ev| {
            d.begin(seed, ev);
            Ok(())
        })
    }

    /// R-030 移動。
    #[rule(command, name = "move")]
    pub fn walk(state: Dungeon, dir: Dir) -> Outcome {
        state.exec(Kind::Timed, |d, ev| d.act_move(dir, ev))
    }

    /// R-035 待つ。
    #[rule(command)]
    pub fn wait(state: Dungeon) -> Outcome {
        state.exec(Kind::Timed, |_, ev| {
            ev.push(Event::Waited);
            Ok(())
        })
    }

    /// R-034 降りる。
    #[rule(command)]
    pub fn descend(state: Dungeon) -> Outcome {
        state.exec(Kind::Untimed, |d, ev| d.act_descend(ev))
    }

    /// R-060 使う。
    #[rule(command, name = "use")]
    pub fn apply(state: Dungeon, slot: u8) -> Outcome {
        state.exec(Kind::Timed, |d, ev| d.act_use(slot, ev))
    }

    /// R-064 振る。
    #[rule(command)]
    pub fn zap(state: Dungeon, slot: u8, dir: Dir) -> Outcome {
        state.exec(Kind::Timed, |d, ev| d.act_zap(slot, dir, ev))
    }

    /// R-065 投げる。
    #[rule(command)]
    pub fn throw(state: Dungeon, slot: u8, dir: Dir) -> Outcome {
        state.exec(Kind::Timed, |d, ev| d.act_throw(slot, dir, ev))
    }

    /// R-067 置く。
    #[rule(command, name = "drop")]
    pub fn put(state: Dungeon, slot: u8) -> Outcome {
        state.exec(Kind::Timed, |d, ev| d.act_drop(slot, ev))
    }

    /// R-068 装備。
    #[rule(command)]
    pub fn equip(state: Dungeon, slot: u8) -> Outcome {
        state.exec(Kind::Timed, |d, ev| d.act_equip(slot, ev))
    }

    /// R-090 仕込み: 敵を置く。
    #[rule(command, staging)]
    pub fn place(state: Dungeon, kind: MonsterKind, x: u8, y: u8) -> Outcome {
        state.exec(Kind::Arrange, |d, ev| d.arr_place(kind, x, y, ev))
    }

    /// R-091 仕込み: 持ち物に足す。
    #[rule(command, staging)]
    pub fn give(state: Dungeon, kind: ItemKind) -> Outcome {
        state.exec(Kind::Arrange, |d, ev| d.arr_give(kind, ev))
    }

    /// R-092 仕込み: 罠を置く。
    #[rule(command, staging)]
    pub fn trap(state: Dungeon, kind: TrapKind, x: u8, y: u8) -> Outcome {
        state.exec(Kind::Arrange, |d, ev| d.arr_trap(kind, x, y, ev))
    }

    /// R-093 仕込み: 階を移る。
    #[rule(command, staging)]
    pub fn warp(state: Dungeon, floor: u8) -> Outcome {
        state.exec(Kind::Arrange, |d, ev| d.arr_warp(floor, ev))
    }

    /// 9 章。終了していなければ常に入力待ち(I-13)。
    #[rule(status)]
    pub fn status(state: &Dungeon) -> omochabox::Status {
        match state.finished {
            Some(f) => f.status(),
            None => omochabox::Status::awaiting(),
        }
    }

    /// 行動駆動: ログの見出しは外周のステップ数(0 のまま)ではなく、ゲームのターン数。
    #[rule(clock)]
    pub fn clock(state: &Dungeon) -> Option<u64> {
        Some(u64::from(state.turn))
    }
}
