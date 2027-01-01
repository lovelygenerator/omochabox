//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。
//!
//! 登録は `delve` の1つ。`--as` を付けなければ審判視点で、アイテムは本当の名前
//! (未識別は見た目の名前を併記)、敵は全部。プレイヤー視点は `--as player`。審判だけのイベントを落とし、
//! 未識別のアイテムの本当の種類を伏せるのはルールの `Visibility`(`item: None`)。
//! ここは伏せた形の文言(見た目の名前)も出す。`show` は `NarrateAs::state_as` で `view(state, Player)`。

use crate::delve::data::{Item, Pos, Tile, H, W};
use crate::delve::rules::Rules;
use crate::delve::{
    view, Actor, Arrangement, Dungeon, Event, Finish, Ignore, ItemNote, ItemView, Role, View,
};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::{Narrate, NarrateAs};

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
/// プレイヤー視点は `--as player`(付けなければ審判)。
pub const ENTRIES: &[Entry] = &[Entry::with_roles::<RefereeText>("delve")];

fn ignore(r: Ignore) -> &'static str {
    match r {
        Ignore::Finished => "終了した後",
        Ignore::NotStarted => "開始前",
        Ignore::AlreadyStarted => "もう始まっている",
        Ignore::Blocked => "通れない",
        Ignore::NotOnStairs => "階段の上ではない",
        Ignore::NoItem => "その番号の持ち物はない",
        Ignore::UseZap => "杖は zap で振る",
        Ignore::UseEquip => "武器・盾は equip で装備する",
        Ignore::CannotUse => "使えない",
        Ignore::NotStaff => "杖ではない",
        Ignore::Equipped => "装備中は投げられない",
        Ignore::Occupied => "ここには置けない",
        Ignore::NotEquipment => "装備できない",
        Ignore::BadPosition => "そこには置けない",
        Ignore::InventoryFull => "持ち物がいっぱい",
        Ignore::BadFloor => "その階はない",
    }
}

/// 見た目の名前を併記しない名前(識別済みの表示)。
fn true_name(item: &Item) -> String {
    item.true_name()
}

/// アイテムの名前。審判は本当の名前(未識別なら見た目の名前を併記)、
/// プレイヤー(本当の種類を伏せた形)は R-071 の表示名。
fn note_name(n: &ItemNote) -> String {
    let look = || n.category.look_name(n.look);
    match (n.item, n.known) {
        (Some(item), true) => true_name(&item),
        (Some(item), false) => format!("{}({})", true_name(&item), look()),
        (None, _) => look().to_string(),
    }
}

fn view_name(iv: &ItemView) -> String {
    match (iv.item, iv.look) {
        (Some(item), Some(look)) => {
            format!("{}({})", true_name(&item), iv.category.look_name(look))
        }
        (Some(item), None) => true_name(&item),
        (None, Some(look)) => iv.category.look_name(look).to_string(),
        (None, None) => "?".to_string(),
    }
}

fn actor(a: &Actor) -> String {
    match a {
        Actor::Player => "あなた".to_string(),
        Actor::Monster { id, kind } => format!("{}(m{id})", kind.def().name),
    }
}

fn text(event: &Event) -> String {
    use Event::*;
    let name = note_name;
    match event {
        Started { seed } => format!("開始(シード {seed})"),
        Arrived { floor } => format!("{floor}階に着いた"),
        Moved { to } => format!("{to} へ移った"),
        Waited => "その場で待った".to_string(),
        Attacked { by, target, damage } => {
            format!(
                "{} の攻撃が {} に {damage} ダメージ",
                actor(by),
                actor(target)
            )
        }
        Missed { by, target } => format!("{} の攻撃は {} に外れた", actor(by), actor(target)),
        Shot { by, hit, damage } => {
            if *hit {
                format!("{} の矢が当たって {damage} ダメージ", actor(by))
            } else {
                format!("{} の矢は外れた", actor(by))
            }
        }
        Breathed { by, damage } => format!("{} の炎で {damage} ダメージ", actor(by)),
        Killed { id, kind } => format!("{}(m{id})を倒した", kind.def().name),
        LevelUp { level } => format!("レベル {level} に上がった"),
        PickedUp { item } => format!("{} を拾った", name(item)),
        InventoryFull { item } => format!("持ち物がいっぱいで {} を拾えない", name(item)),
        Used { item } => format!("{} を使った", name(item)),
        Ate { item } => format!("{} を食べた", name(item)),
        Healed { amount } => format!("HP が {amount} 回復した"),
        StrengthChanged { strength } => format!("ちからが {strength} になった"),
        FellAsleep => "眠ってしまった".to_string(),
        Woke => "目が覚めた".to_string(),
        Identified { kind, look } => {
            let item = Item::new(*kind);
            format!(
                "{} は {} だった",
                item.category().look_name(*look),
                kind.def().name
            )
        }
        NothingToIdentify => "識別するものがなかった".to_string(),
        MapRevealed => "この階の地図が分かった".to_string(),
        Slept { ids } => {
            if ids.is_empty() {
                "眠らせる敵がいなかった".to_string()
            } else {
                let list: Vec<String> = ids.iter().map(|i| format!("m{i}")).collect();
                format!("{} が眠った", list.join(" "))
            }
        }
        Blessed => "装備が強くなった".to_string(),
        Zapped { item, target } => format!("{} を振り {} に当たった", name(item), actor(target)),
        ZapEmpty { item } => format!("{} を振ったが何も起きない", name(item)),
        ZapMissed { item } => format!("{} を振ったが当たらなかった", name(item)),
        Thrown { item } => format!("{} を投げた", name(item)),
        ThrowMissed { item } => format!("{} は外れた", name(item)),
        PotionHit { item, target } => format!("{} が {} に効いた", name(item), actor(target)),
        Dropped { item } => format!("{} を足元に置いた", name(item)),
        Lost { item } => format!("{} は消えてしまった", name(item)),
        Equipped { item } => format!("{} を装備した", name(item)),
        Unequipped { item } => format!("{} を外した", name(item)),
        Stolen { by, item } => format!("{} に {} を盗まれた", actor(by), name(item)),
        Warped { id, to } => format!("m{id} が {to} へワープした"),
        TrapTriggered { kind } => format!("{}の罠を踏んだ", kind.name()),
        DenAwakened => "敵の巣だ!".to_string(),
        Hungry => "おなかが減ってきた".to_string(),
        Starving => "空腹で倒れそうだ".to_string(),
        Spawned { id, kind, at } => format!("{}(m{id})が {at} に湧いた", kind.def().name),
        Arranged { what } => match what {
            Arrangement::Place { kind, at, id } => {
                format!("[仕込み] {}(m{id})を {at} に置いた", kind.def().name)
            }
            Arrangement::Give { kind } => format!("[仕込み] {} を持たせた", kind.def().name),
            Arrangement::Trap { kind, at } => {
                format!("[仕込み] {}の罠を {at} に置いた", kind.name())
            }
            Arrangement::Warp { floor } => format!("[仕込み] {floor}階へ移る"),
        },
        Cleared { turn, level } => format!("クリア!(ターン {turn}、レベル {level})"),
        Died { by } => format!("倒れた(死因 {by})"),
        Ignored { reason } => format!("(無視: {})", ignore(*reason)),
    }
}

fn state_lines(v: &View) -> Vec<String> {
    if !v.started {
        return vec!["開始前".to_string()];
    }
    let mut grid: Vec<Vec<char>> = (0..H)
        .map(|y| {
            (0..W)
                .map(|x| v.map[Pos::new(x, y)].map_or(' ', |t: Tile| t.glyph()))
                .collect()
        })
        .collect();
    let mut put = |x: i32, y: i32, c: char| grid[y as usize][x as usize] = c;
    for (p, _) in &v.traps {
        put(p.x, p.y, '^');
    }
    for (p, iv) in &v.items {
        put(p.x, p.y, iv.category.glyph());
    }
    for m in &v.monsters {
        put(m.pos.x, m.pos.y, m.kind.def().glyph);
    }
    put(v.player.x, v.player.y, '@');

    let finished = match v.finished {
        None => String::new(),
        Some(Finish::Clear { .. }) => " [クリア]".to_string(),
        Some(Finish::Dead { .. }) => " [死亡]".to_string(),
    };
    let mut lines = vec![format!(
        "{}階 ターン{} HP {}/{} ちから{} Lv{} 経験{} 満腹{}{finished}",
        v.floor, v.turn, v.hp, v.max_hp, v.strength, v.level, v.exp, v.satiety
    )];
    for row in grid {
        let s: String = row.into_iter().collect();
        lines.push(s.trim_end().to_string());
    }
    let inv: Vec<String> = v
        .inventory
        .iter()
        .enumerate()
        .map(|(i, iv)| {
            let eq = if iv.equipped { "(装備)" } else { "" };
            format!("{}){}{eq}", i + 1, view_name(iv))
        })
        .collect();
    lines.push(format!("持ち物: {}", inv.join(" ")));
    let mons: Vec<String> = v
        .monsters
        .iter()
        .map(|m| {
            let z = if m.asleep { " 眠り" } else { "" };
            format!("m{} {}{} HP{}{z}", m.id, m.kind.def().name, m.pos, m.hp)
        })
        .collect();
    lines.push(format!("敵: {}", mons.join(" / ")).trim_end().to_string());
    let items_on_floor: Vec<String> = v
        .items
        .iter()
        .map(|(p, iv)| format!("{}{p}", view_name(iv)))
        .collect();
    lines.push(
        format!("床: {}", items_on_floor.join(" / "))
            .trim_end()
            .to_string(),
    );
    lines
}

/// 表示(`delve`)。`Narrate` は審判の `show`、`NarrateAs` はプレイヤーから見た `show`。
pub struct RefereeText;

impl Narrate for RefereeText {
    type Rules = Rules;
    const STEP: &'static str = "ターン";

    fn event(event: &Event) -> String {
        text(event)
    }

    fn state(state: &Dungeon) -> Vec<String> {
        state_lines(&view(state, None))
    }
}

impl NarrateAs for RefereeText {
    fn state_as(state: &Dungeon, _role: &Role) -> Vec<String> {
        state_lines(&view(state, Some(Role::Player)))
    }
}
