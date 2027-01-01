//! 見え方(SPEC 5.11 R-112)。ルールではない純粋関数。
//!
//! プレイヤー視点の `View` には、未識別の種類の本当の名前・視界の外の敵・見つかっていない罠・
//! 乱数・シードを入れない(I-10)。未識別のアイテムは `ItemView::item` が `None` になる(型で保証)。

use super::data::{Category, Item, Map, MonsterKind, Pos, Tile, TrapKind};
use super::{Dungeon, Finish, Sleep};

/// 役割(`omochabox::Visibility::Role`): プレイヤーだけ。審判は役割に含めない(役割を指定しない見る人が審判)。
/// 名前は `player`(CLI の `--as player`)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "役割")]
pub enum Role {
    /// プレイヤー
    Player,
}

/// 見える敵。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MonsterView {
    /// 番号
    pub id: u32,
    /// 種類
    pub kind: MonsterKind,
    /// 位置
    pub pos: Pos,
    /// HP
    pub hp: i32,
    /// 眠っているか
    pub asleep: bool,
}

/// 見えるアイテム。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ItemView {
    /// 分類(見た目で分かる)
    pub category: Category,
    /// 本当の中身。プレイヤー視点で未識別なら `None`
    pub item: Option<Item>,
    /// 未識別なら見た目の番号
    pub look: Option<u8>,
    /// 装備中か
    pub equipped: bool,
}

/// 見え方。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct View {
    /// 見る人(`None` は審判)
    pub viewer: Option<Role>,
    /// 開始したか
    pub started: bool,
    /// 終わり方
    pub finished: Option<Finish>,
    /// 階
    pub floor: u8,
    /// ターン
    pub turn: u32,
    /// HP
    pub hp: i32,
    /// 最大 HP
    pub max_hp: i32,
    /// ちから
    pub strength: u8,
    /// レベル
    pub level: u8,
    /// 経験値
    pub exp: u32,
    /// 腹ぐあい
    pub satiety: u8,
    /// プレイヤーの位置
    pub player: Pos,
    /// 地形。プレイヤー視点で記憶にないマス・開始前は `None`
    pub map: Map<Option<Tile>>,
    /// 見える敵(id 昇順)
    pub monsters: Vec<MonsterView>,
    /// 見える床のアイテム
    pub items: Vec<(Pos, ItemView)>,
    /// 見える罠
    pub traps: Vec<(Pos, TrapKind)>,
    /// 持ち物(順に。番号は 1 始まり)
    pub inventory: Vec<ItemView>,
}

impl View {
    /// 座標の地形(マップの外・記憶にないマスは `None`)。
    pub fn tile(&self, p: Pos) -> Option<Tile> {
        if p.inside() {
            self.map[p]
        } else {
            None
        }
    }
}

fn item_view(d: &Dungeon, item: Item, viewer: Option<Role>) -> ItemView {
    let known = d.is_identified(item.kind);
    let look = (!known).then(|| d.look_of(item.kind));
    ItemView {
        category: item.category(),
        item: (known || viewer.is_none()).then_some(item),
        look,
        equipped: item.equipped,
    }
}

/// R-112 見え方。`viewer` は役割(`None` は審判。見本の規約)。
pub fn view(d: &Dungeon, viewer: Option<Role>) -> View {
    let referee = viewer.is_none();
    let pp = d.player.pos;
    let map = Map::from_fn(|p: Pos| (d.started && (referee || d.memory[p])).then_some(d.map[p]));
    let monsters = d
        .monsters
        .iter()
        .filter(|m| referee || d.sees(pp, m.pos))
        .map(|m| MonsterView {
            id: m.id,
            kind: m.kind,
            pos: m.pos,
            hp: m.hp,
            asleep: m.sleep != Sleep::None,
        })
        .collect();
    let items = d
        .items
        .iter()
        .filter(|(p, _)| referee || d.map_revealed || d.sees(pp, *p))
        .map(|(p, i)| (*p, item_view(d, *i, viewer)))
        .collect();
    let traps = d
        .traps
        .iter()
        .filter(|t| referee || t.known)
        .map(|t| (t.pos, t.kind))
        .collect();
    let inventory = d
        .player
        .inventory
        .iter()
        .map(|i| item_view(d, *i, viewer))
        .collect();
    View {
        viewer,
        started: d.started,
        finished: d.finished,
        floor: d.floor,
        turn: d.turn,
        hp: d.player.hp,
        max_hp: d.player.max_hp,
        strength: d.player.strength,
        level: d.player.level,
        exp: d.player.exp,
        satiety: d.player.satiety,
        player: pp,
        map,
        monsters,
        items,
        traps,
        inventory,
    }
}
