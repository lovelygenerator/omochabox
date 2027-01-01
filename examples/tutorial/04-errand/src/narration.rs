//! 表示文言(ルールの外側)。全体 `errand` と戦闘だけ `battle` の2つを登録する。
//! 戦闘の文言は1つの関数(`battle_event`)を両方から使う(入れ子のルール集合は表示も入れ子にできる)。

use crate::battle::{self, Battle, BattleEnd, BattlePhase, Side};
use crate::data::{Foe, Hero, Item, MAX_HP};
use crate::errand::{self, End, Errand, Event, Ignore, Line, Phase, Quest};
use crate::field::{self, Pos, Tile};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::{Narrate, Starts};

/// CLI・テストが名前で選ぶルール集合の登録表(全体の台本は `scenarios/*.scn`、戦闘だけは `scenarios/battle/*.scn`)。
pub const ENTRIES: &[Entry] = &[
    Entry::new::<ErrandText>("errand").starts::<ErrandText>(),
    Entry::new::<BattleText>("battle"),
];

/// 全体の表示。
pub struct ErrandText;
/// 戦闘だけの表示。
pub struct BattleText;

/// 敵の名前。
pub fn foe(f: Foe) -> &'static str {
    match f {
        Foe::Slime => "スライム",
        Foe::Wolf => "オオカミ",
        Foe::Boss => "森のヌシ",
    }
}

fn item(i: Item) -> &'static str {
    match i {
        Item::Potion => "薬",
        Item::Sword => "剣",
    }
}

fn pos(p: Pos) -> String {
    format!("({},{})", p.x, p.y)
}

fn end(e: BattleEnd) -> String {
    match e {
        BattleEnd::Won { gold } => format!("勝った(+{gold}G)"),
        BattleEnd::Fled => "逃げた".into(),
        BattleEnd::Lost => "負けた".into(),
    }
}

fn battle_ignore(r: battle::Ignore) -> &'static str {
    match r {
        battle::Ignore::AlreadyBegun => "もう始まっている",
        battle::Ignore::NotFighting => "戦っていない",
        battle::Ignore::NoPotion => "薬がない",
        battle::Ignore::FullHp => "HP は満タン",
        battle::Ignore::CannotRun => "逃げられない",
    }
}

fn ignore(r: Ignore) -> &'static str {
    match r {
        Ignore::NotStarted => "まだ始めていない",
        Ignore::AlreadyStarted => "もう始めている",
        Ignore::Finished => "もう終わった",
        Ignore::NotHere => "ここではできない",
        Ignore::NoGold => "お金が足りない",
        Ignore::BagFull => "薬はもう持てない",
        Ignore::HaveSword => "剣はもう持っている",
        Ignore::FullHp => "HP は満タン",
        Ignore::Wall => "壁",
        Ignore::NoPotion => "薬がない",
    }
}

/// 戦闘の出来事の文言(全体・戦闘だけの両方で使う)。
pub fn battle_event(e: &battle::Event) -> String {
    match e {
        battle::Event::Begun { foe: f } => format!("{}があらわれた", foe(*f)),
        battle::Event::Hit {
            by: Side::Hero,
            damage,
        } => format!("勇者の攻撃: {damage} のダメージ"),
        battle::Event::Hit {
            by: Side::Foe,
            damage,
        } => format!("敵の攻撃: 勇者に {damage} のダメージ"),
        battle::Event::Defended => "勇者は身を守っている".into(),
        battle::Event::Drank { hp } => format!("薬を飲んだ(HP {hp})"),
        battle::Event::RunFailed => "逃げられなかった".into(),
        battle::Event::Charged => "敵は力をためている".into(),
        battle::Event::Enraged => "敵は怒った".into(),
        battle::Event::Ended { end: e } => format!("戦闘の決着: {}", end(*e)),
        battle::Event::Ignored { reason } => format!("(無視: {})", battle_ignore(*reason)),
    }
}

fn hero(h: &Hero) -> String {
    format!(
        "HP {}/{MAX_HP} お金 {}G 薬 {}{}",
        h.hp,
        h.gold,
        h.potions,
        if h.sword { " 剣" } else { "" }
    )
}

/// 戦闘の状態の文言。
pub fn battle_state(b: &Battle) -> String {
    let mut s = format!(
        "{} HP {}/{} 敵の行動 {} 回",
        foe(b.foe),
        b.foe_hp,
        b.def().hp,
        b.turn
    );
    if b.charged {
        s.push_str(" 力をためている");
    }
    if b.angry {
        s.push_str(" 怒っている");
    }
    format!("{s} / 勇者 {}", hero(&b.hero))
}

/// 森の地図(上が奥)。`@` 勇者、`#` 壁、`T` 村、`B` ヌシ(倒した後は `.`)。
pub fn field_map(at: Option<Pos>, herb: bool) -> Vec<String> {
    (0..field::H)
        .rev()
        .map(|y| {
            let row: String = (0..field::W)
                .map(|x| {
                    let p = Pos { x, y };
                    if at == Some(p) {
                        return '@';
                    }
                    match field::tile(p) {
                        Tile::Wall => '#',
                        Tile::Grass => '.',
                        Tile::Town => 'T',
                        Tile::Boss if herb => '.',
                        Tile::Boss => 'B',
                    }
                })
                .collect();
            format!("  {y}|{row}|")
        })
        .collect()
}

impl Narrate for ErrandText {
    type Rules = errand::rules::Rules;
    const STEP: &'static str = "歩";

    fn event(e: &Event) -> String {
        match e {
            Event::Started { seed } => format!("開始: シード {seed}"),
            Event::Talked { line } => match line {
                Line::Request => "長老「森のヌシを倒して薬草を取ってきておくれ」".into(),
                Line::Remind => "長老「薬草はまだかのう」".into(),
                Line::Thanks => "長老「ありがとう、これで村は助かる」".into(),
            },
            Event::Bought { item: i, gold } => format!("{}を買った(残り {gold}G)", item(*i)),
            Event::Rested => "宿で休んだ(HP 満タン)".into(),
            Event::WentOut => "森へ出た".into(),
            Event::CameHome => "村へ戻った".into(),
            Event::Walked { to } => format!("歩いた → {}", pos(*to)),
            Event::Drank { hp } => format!("薬を飲んだ(HP {hp})"),
            Event::Encountered { foe: f } => format!("{}があらわれた", foe(*f)),
            Event::Battle(b) => format!("[戦闘] {}", battle_event(b)),
            Event::BattleEnded {
                result: BattleEnd::Lost,
            } => "勇者は倒れた".into(),
            Event::BattleEnded { result } => format!("森へ戻った({})", end(*result)),
            Event::Finished { result: End::Clear } => "クリア".into(),
            Event::Finished {
                result: End::GameOver { foe: f },
            } => format!("ゲームオーバー({}に負けた)", foe(*f)),
            Event::Ignored { reason } => format!("(無視: {})", ignore(*reason)),
        }
    }

    fn minor(e: &Event, _: &Errand) -> bool {
        matches!(e, Event::Walked { .. })
    }

    fn state(s: &Errand) -> Vec<String> {
        let quest = match s.quest {
            Quest::NotAsked => "頼まれていない",
            Quest::Asked => "頼まれた",
            Quest::HaveHerb => "薬草を持っている",
            Quest::Done => "渡した",
        };
        let head = format!(
            "{} / 勇者 {} / 頼まれ事: {quest} / 歩数 {} 戦闘 {} 回",
            scene(&s.phase),
            hero(&s.current_hero()),
            s.steps,
            s.battles
        );
        let mut out = vec![head];
        match &s.phase {
            Phase::Field { at } => out.extend(field_map(Some(*at), s.quest >= Quest::HaveHerb)),
            Phase::Battle { battle, .. } => out.push(battle_state(battle)),
            _ => {}
        }
        out
    }
}

/// シーンの名前。
pub fn scene(p: &Phase) -> String {
    match p {
        Phase::Ready => "始める前".into(),
        Phase::Town => "村".into(),
        Phase::Field { at } => format!("森 {}", pos(*at)),
        Phase::Battle { at, .. } => format!("戦闘({})", pos(*at)),
        Phase::Finished(End::Clear) => "クリア".into(),
        Phase::Finished(End::GameOver { .. }) => "ゲームオーバー".into(),
    }
}

impl Starts for ErrandText {
    const STARTS: &'static [&'static str] = &["forest", "boss"];

    fn start(name: &str) -> Option<Errand> {
        match name {
            "forest" => Some(errand::at_forest(841)),
            "boss" => Some(errand::before_boss(2)),
            _ => None,
        }
    }
}

impl Narrate for BattleText {
    type Rules = battle::rules::Rules;
    const STEP: &'static str = "t";

    fn event(e: &battle::Event) -> String {
        battle_event(e)
    }

    fn state(b: &Battle) -> Vec<String> {
        match b.phase {
            BattlePhase::Ready => vec!["始まる前".into()],
            _ => vec![battle_state(b)],
        }
    }
}
