//! delve の画面(Macroquad)。ここはルールを書かない。やることは次の3つだけ:
//!   1. 見る人の見え方(`view`)を描く。プレイヤーからは、記憶したマスと見えている敵・アイテムだけが見える
//!   2. キーをコマンドに変えて `Runtime::command` に渡す(1コマンド = プレイヤーの1行動)
//!   3. Tab で遊び手(`bot::Delver`)に任せる・台本を再生する(どちらも少し間をおいて1手ずつ)
//!
//! 使い方:
//!   cargo run -p game-roguelike-delve-view                     # 遊ぶ(シード 1)
//!   cargo run -p game-roguelike-delve-view -- --seed 42        # シードを選ぶ
//!   cargo run -p game-roguelike-delve-view -- examples/game/roguelike/delve/scenarios/clear.scn  # 台本を再生
//!   cargo run -p game-roguelike-delve-view -- --auto --shot 300 out.png                          # 遊び手で 300 手進めて保存
//!
//! 操作: 移動 = テンキー / hjklyubn / 矢印キー、待つ = . か テンキー5、降りる = Enter、
//!   使う = G → 持ち物の文字、振る = Z → 文字 → 方向、投げる = T → 文字 → 方向、置く = D → 文字、装備 = E → 文字、
//!   Esc = やめる、Tab = 遊び手に任せる / 戻す、V = 見る人(プレイヤー ⇔ 審判)、R = 新しいシードで最初から

use std::str::FromStr;

use game_roguelike_delve::bot::Delver;
use game_roguelike_delve::delve::data::{Category, Dir, Pos, Tile, H, W};
use game_roguelike_delve::delve::rules::{Command, Rules};
use game_roguelike_delve::delve::{
    view, Actor, Dungeon, Event, Finish, ItemNote, ItemView, Role, View,
};
use macroquad::prelude::*;
use omochabox::{Seen, Visibility};
use omochabox_runtime::scenario::{self, Action};
use omochabox_runtime::{Runtime, ValueRuntime};

/// マスの大きさ(画面の点)。
const CELL: f32 = 16.0;
const TOP: f32 = 34.0;
const PANEL_X: f32 = W as f32 * CELL + 16.0;
/// 遊び手の1手の間(秒)。
const AUTO_SECONDS: f32 = 0.06;
/// 台本の1手の間(秒)。何が起きたかを目で追える速さにする。
const SCRIPT_SECONDS: f32 = 0.15;
const LOG_LINES: usize = 10;

/// 見た目の名前(英数字。既定のフォントで描けるように)。
fn look_name(category: Category, look: u8) -> String {
    let i = look as usize;
    match category {
        Category::Potion => format!("{} potion", ["red", "blue", "yellow", "white"][i % 4]),
        Category::Scroll => format!("{} scroll", ["old", "yellowed", "torn", "burnt"][i % 4]),
        Category::Staff => format!("{} staff", ["bent", "thin", "knotted"][i % 3]),
        _ => "?".to_string(),
    }
}

fn item_name(iv: &ItemView) -> String {
    match (iv.item, iv.look) {
        (Some(i), _) => match iv.category {
            Category::Staff => format!("{}[{}]", i.kind, i.charges),
            Category::Weapon | Category::Shield => format!("{}+{}", i.kind, i.plus),
            _ => i.kind.to_string(),
        },
        (None, Some(look)) => look_name(iv.category, look),
        (None, None) => "?".to_string(),
    }
}

fn note_name(n: &ItemNote) -> String {
    match n.item {
        Some(i) if n.known => i.kind.to_string(),
        _ => look_name(n.category, n.look),
    }
}

fn actor(a: &Actor) -> String {
    match a {
        Actor::Player => "you".to_string(),
        Actor::Monster { kind, .. } => kind.to_string(),
    }
}

/// 出来事を1行の英語にする。
fn describe(e: &Event) -> Option<String> {
    Some(match e {
        Event::Arrived { floor } => format!("-- floor {floor}"),
        Event::Attacked { by, target, damage } => {
            format!("{} hit {} ({damage})", actor(by), actor(target))
        }
        Event::Missed { by, target } => format!("{} missed {}", actor(by), actor(target)),
        Event::Shot { by, hit, damage } => {
            if *hit {
                format!("{} shot you ({damage})", actor(by))
            } else {
                format!("{} shot and missed", actor(by))
            }
        }
        Event::Breathed { by, damage } => format!("{} breathed fire ({damage})", actor(by)),
        Event::Killed { kind, .. } => format!("{kind} defeated"),
        Event::LevelUp { level } => format!("level up: {level}"),
        Event::PickedUp { item } => format!("picked up {}", note_name(item)),
        Event::InventoryFull { item } => format!("no room for {}", note_name(item)),
        Event::Used { item } => format!("used {}", note_name(item)),
        Event::Ate { item } => format!("ate {}", note_name(item)),
        Event::Healed { amount } => format!("healed {amount}"),
        Event::StrengthChanged { strength } => format!("strength {strength}"),
        Event::FellAsleep => "you fell asleep".into(),
        Event::Woke => "you woke up".into(),
        Event::Identified { kind, .. } => format!("identified: {kind}"),
        Event::MapRevealed => "the map is revealed".into(),
        Event::Slept { ids } => format!("{} monster(s) fell asleep", ids.len()),
        Event::Blessed => "your equipment glows".into(),
        Event::Zapped { item, target } => {
            format!("zapped {} at {}", note_name(item), actor(target))
        }
        Event::ZapEmpty { .. } => "the staff is empty".into(),
        Event::ZapMissed { .. } => "the zap missed".into(),
        Event::Thrown { item } => format!("threw {}", note_name(item)),
        Event::Equipped { item } => format!("equipped {}", note_name(item)),
        Event::Unequipped { item } => format!("took off {}", note_name(item)),
        Event::Stolen { by, item } => format!("{} stole {}", actor(by), note_name(item)),
        Event::TrapTriggered { kind } => format!("trap: {kind}"),
        Event::DenAwakened => "a den! the monsters wake up".into(),
        Event::Hungry => "you are hungry".into(),
        Event::Starving => "you are starving".into(),
        Event::Cleared { turn, level } => format!("CLEAR at turn {turn} (level {level})"),
        Event::Died { by } => format!("you died ({by:?})"),
        Event::Ignored { reason } => format!("(ignored: {reason:?})"),
        _ => return None,
    })
}

/// 方向のキー(テンキー・hjklyubn・矢印キー)。
fn dir_key() -> Option<Dir> {
    let keys: [(&[KeyCode], Dir); 8] = [
        (&[KeyCode::Kp8, KeyCode::K, KeyCode::Up], Dir::N),
        (&[KeyCode::Kp9, KeyCode::U], Dir::Ne),
        (&[KeyCode::Kp6, KeyCode::L, KeyCode::Right], Dir::E),
        (&[KeyCode::Kp3, KeyCode::N], Dir::Se),
        (&[KeyCode::Kp2, KeyCode::J, KeyCode::Down], Dir::S),
        (&[KeyCode::Kp1, KeyCode::B], Dir::Sw),
        (&[KeyCode::Kp4, KeyCode::H, KeyCode::Left], Dir::W),
        (&[KeyCode::Kp7, KeyCode::Y], Dir::Nw),
    ];
    keys.iter()
        .find(|(ks, _)| ks.iter().any(|k| is_key_pressed(*k)))
        .map(|(_, d)| *d)
}

/// 持ち物の文字(a〜t)。
fn letter_key() -> Option<u8> {
    let letters = [
        KeyCode::A,
        KeyCode::B,
        KeyCode::C,
        KeyCode::D,
        KeyCode::E,
        KeyCode::F,
        KeyCode::G,
        KeyCode::H,
        KeyCode::I,
        KeyCode::J,
        KeyCode::K,
        KeyCode::L,
        KeyCode::M,
        KeyCode::N,
        KeyCode::O,
        KeyCode::P,
        KeyCode::Q,
        KeyCode::R,
        KeyCode::S,
        KeyCode::T,
    ];
    letters
        .iter()
        .position(|k| is_key_pressed(*k))
        .map(|i| i as u8 + 1)
}

/// 入力の途中の状態(何をするかを選んだ後、持ち物・方向を待つ)。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    None,
    Use,
    Drop,
    Equip,
    Zap(Option<u8>),
    Throw(Option<u8>),
}

struct Options {
    script: Option<String>,
    shot: Option<(usize, String)>,
    seed: u64,
    auto: bool,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut opts = Options {
        script: None,
        shot: None,
        seed: 1,
        auto: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--shot" => {
                let n = args
                    .next()
                    .and_then(|t| t.parse().ok())
                    .expect("--shot <手> <png>");
                opts.shot = Some((n, args.next().expect("--shot <手> <png>")));
            }
            "--seed" => {
                opts.seed = args
                    .next()
                    .and_then(|t| t.parse().ok())
                    .expect("--seed <数>")
            }
            "--auto" => opts.auto = true,
            _ => opts.script = Some(arg),
        }
    }
    opts
}

struct Script {
    viewer: Option<Role>,
    /// (台本の行番号, コマンド)
    commands: Vec<(usize, Command)>,
}

/// 台本の名前と中身。ブラウザ(wasm)には引数もファイルもないので、ページが渡す `scenario.scn` を読む
/// (なければ自分で遊ぶ)。
async fn read_script(path: Option<&str>) -> Option<(String, String)> {
    if cfg!(target_arch = "wasm32") {
        let path = "scenario.scn".to_string();
        let source = load_string(&path).await.ok()?;
        return Some((path, source));
    }
    let path = path?.to_string();
    let source =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path} を読めません: {e}"));
    Some((path, source))
}

/// 台本の何行目を実行しているかを、ブラウザのページに伝える(`playground/src/game.js` が受け取る)。
/// 手元で動かすときは何もしない。
fn tell_line(line: usize) {
    if cfg!(target_arch = "wasm32") {
        info!("scenario line {}", line);
    }
}

fn load_script(path: &str, source: &str) -> Script {
    let header = scenario::header(source).unwrap_or_else(|e| panic!("{path}: {e}"));
    let viewer = header.role.map(|(_, name)| {
        Role::from_str(&name).unwrap_or_else(|_| panic!("{path}: 役割 {name} はない"))
    });
    let commands = scenario::parse::<Rules>(source)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .into_iter()
        .filter_map(|line| match line.action {
            Action::Command(c) => Some((line.number, c)),
            _ => None,
        })
        .collect();
    Script { viewer, commands }
}

struct App {
    sim: ValueRuntime<Rules>,
    script: Option<Vec<(usize, Command)>>,
    next: usize,
    viewer: Option<Role>,
    auto: bool,
    bot: Delver,
    pending: Pending,
    log: Vec<String>,
    timer: f32,
    played: usize,
    seed: u64,
}

impl App {
    fn new(seed: u64, auto: bool, script: Option<&Script>) -> Self {
        let mut app = App {
            sim: ValueRuntime::from_state(Dungeon::default()),
            script: script.map(|s| s.commands.clone()),
            next: 0,
            viewer: script.map_or(Some(Role::Player), |s| s.viewer),
            auto,
            bot: Delver::default(),
            pending: Pending::None,
            log: Vec::new(),
            timer: 0.0,
            played: 0,
            seed,
        };
        if app.script.is_none() {
            app.command(Command::Start { seed });
        }
        app
    }

    fn command(&mut self, c: Command) {
        let events = self.sim.command(c);
        self.played += 1;
        for e in events {
            let shown = match Rules::event_scope(&e).seen_by(self.viewer.as_ref()) {
                Seen::Hidden => continue,
                Seen::Same => e,
                Seen::Other(e) => e,
            };
            if let Some(line) = describe(&shown) {
                self.log.push(line);
            }
        }
    }

    /// 台本か遊び手の次の1手。進めたら真。
    fn advance(&mut self) -> bool {
        if let Some(script) = &self.script {
            let Some((line, c)) = script.get(self.next).cloned() else {
                return false;
            };
            self.next += 1;
            tell_line(line);
            self.command(c);
            return true;
        }
        let v = view(self.sim.state(), Some(Role::Player));
        match self.bot.decide(&v) {
            Some(c) => {
                self.command(c);
                true
            }
            None => false,
        }
    }

    fn update(&mut self, dt: f32) {
        if is_key_pressed(KeyCode::V) && self.pending == Pending::None {
            self.viewer = if self.viewer.is_some() {
                None
            } else {
                Some(Role::Player)
            };
        }
        if is_key_pressed(KeyCode::Tab) {
            self.auto = !self.auto;
        }
        if self.script.is_some() || self.auto {
            self.timer += dt;
            let wait = if self.script.is_some() {
                SCRIPT_SECONDS
            } else {
                AUTO_SECONDS
            };
            if self.timer >= wait {
                self.timer = 0.0;
                self.advance();
            }
            return;
        }
        self.keys();
    }

    /// キーをコマンドに変える。
    fn keys(&mut self) {
        if is_key_pressed(KeyCode::Escape) {
            self.pending = Pending::None;
            return;
        }
        match self.pending {
            Pending::None => {
                if let Some(dir) = dir_key() {
                    return self.command(Command::Move { dir });
                }
                if is_key_pressed(KeyCode::Period) || is_key_pressed(KeyCode::Kp5) {
                    return self.command(Command::Wait);
                }
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    return self.command(Command::Descend);
                }
                // 移動の hjklyubn と重ならない文字で選ぶ(U・N・B は移動なので、使う = G、置く = D、装備 = E)
                for (key, p) in [
                    (KeyCode::G, Pending::Use),
                    (KeyCode::D, Pending::Drop),
                    (KeyCode::E, Pending::Equip),
                    (KeyCode::Z, Pending::Zap(None)),
                    (KeyCode::T, Pending::Throw(None)),
                ] {
                    if is_key_pressed(key) {
                        self.pending = p;
                    }
                }
                if is_key_pressed(KeyCode::R) {
                    let seed = self.seed + 1;
                    *self = App::new(seed, self.auto, None);
                }
            }
            Pending::Use | Pending::Drop | Pending::Equip => {
                if let Some(slot) = letter_key() {
                    let c = match self.pending {
                        Pending::Use => Command::Use { slot },
                        Pending::Drop => Command::Drop { slot },
                        _ => Command::Equip { slot },
                    };
                    self.pending = Pending::None;
                    self.command(c);
                }
            }
            Pending::Zap(None) | Pending::Throw(None) => {
                if let Some(slot) = letter_key() {
                    self.pending = match self.pending {
                        Pending::Zap(_) => Pending::Zap(Some(slot)),
                        _ => Pending::Throw(Some(slot)),
                    };
                }
            }
            Pending::Zap(Some(slot)) | Pending::Throw(Some(slot)) => {
                if let Some(dir) = dir_key() {
                    let c = match self.pending {
                        Pending::Zap(_) => Command::Zap { slot, dir },
                        _ => Command::Throw { slot, dir },
                    };
                    self.pending = Pending::None;
                    self.command(c);
                }
            }
        }
    }

    /// 画面の上に出す、台本の進み具合か、遊び手に任せている印。
    fn progress(&self) -> String {
        match &self.script {
            Some(s) if self.next < s.len() => format!("  [SCRIPT {}/{}]", self.next, s.len()),
            Some(s) => format!("  [SCRIPT END {0}/{0}]", s.len()),
            None if self.auto => "  [AUTO]".to_string(),
            None => String::new(),
        }
    }

    fn draw(&self) {
        clear_background(Color::new(0.04, 0.04, 0.05, 1.0));
        let v = view(self.sim.state(), self.viewer);
        self.draw_map(&v);
        self.draw_panel(&v);
    }

    fn draw_map(&self, v: &View) {
        let at = |p: Pos| vec2(p.x as f32 * CELL, TOP + p.y as f32 * CELL);
        for y in 0..H {
            for x in 0..W {
                let p = Pos::new(x, y);
                let Some(tile) = v.tile(p) else { continue };
                let s = at(p);
                let color = match tile {
                    Tile::Wall => Color::new(0.25, 0.22, 0.20, 1.0),
                    Tile::Floor => Color::new(0.16, 0.18, 0.20, 1.0),
                    Tile::Corridor => Color::new(0.12, 0.13, 0.15, 1.0),
                    Tile::Stairs => Color::new(0.20, 0.35, 0.55, 1.0),
                };
                draw_rectangle(s.x, s.y, CELL - 1.0, CELL - 1.0, color);
                if tile == Tile::Stairs {
                    draw_text(">", s.x + 4.0, s.y + 13.0, 18.0, WHITE);
                }
            }
        }
        for (p, _) in &v.traps {
            let s = at(*p);
            draw_text("^", s.x + 4.0, s.y + 14.0, 18.0, ORANGE);
        }
        for (p, iv) in &v.items {
            let s = at(*p);
            let (glyph, color) = match iv.category {
                Category::Potion => ("\"", GREEN),
                Category::Scroll => ("?", SKYBLUE),
                Category::Staff => ("/", VIOLET),
                Category::Weapon => (")", LIGHTGRAY),
                Category::Shield => ("[", LIGHTGRAY),
                Category::Food => ("%", BEIGE),
                Category::Stone => ("*", GRAY),
            };
            draw_text(glyph, s.x + 4.0, s.y + 13.0, 18.0, color);
        }
        for m in &v.monsters {
            let s = at(m.pos);
            let color = if m.asleep { GRAY } else { RED };
            draw_text(
                m.kind.def().glyph.to_string(),
                s.x + 3.0,
                s.y + 13.0,
                20.0,
                color,
            );
        }
        if v.started {
            let s = at(v.player);
            draw_text("@", s.x + 2.0, s.y + 13.0, 20.0, YELLOW);
        }
    }

    fn draw_panel(&self, v: &View) {
        let mut y = TOP + 16.0;
        let line = |y: &mut f32, text: &str, color: Color| {
            draw_text(text, PANEL_X, *y, 18.0, color);
            *y += 19.0;
        };
        let who = if self.viewer.is_some() {
            "player"
        } else {
            "referee"
        };
        draw_text(
            format!(
                "floor {}  turn {}  hp {}/{}  str {}  lv {}  food {}  view: {who}{}",
                v.floor,
                v.turn,
                v.hp,
                v.max_hp,
                v.strength,
                v.level,
                v.satiety,
                self.progress()
            ),
            8.0,
            22.0,
            20.0,
            WHITE,
        );
        y += 6.0;
        line(&mut y, "items:", WHITE);
        for (i, iv) in v.inventory.iter().enumerate() {
            let mark = if iv.equipped { " (worn)" } else { "" };
            line(
                &mut y,
                &format!("{}) {}{mark}", (b'a' + i as u8) as char, item_name(iv)),
                LIGHTGRAY,
            );
        }
        let prompt = match self.pending {
            Pending::None => "",
            Pending::Use => "use which? (a-t)",
            Pending::Drop => "drop which? (a-t)",
            Pending::Equip => "equip which? (a-t)",
            Pending::Zap(None) => "zap which? (a-t)",
            Pending::Throw(None) => "throw which? (a-t)",
            Pending::Zap(Some(_)) | Pending::Throw(Some(_)) => "which direction?",
        };
        if !prompt.is_empty() {
            line(&mut y, prompt, YELLOW);
        }
        let end = match v.finished {
            Some(Finish::Clear { .. }) => Some("CLEARED!"),
            Some(Finish::Dead { .. }) => Some("YOU DIED"),
            None => None,
        };
        if let Some(text) = end {
            draw_text(text, 8.0, TOP + H as f32 * CELL + 40.0, 40.0, YELLOW);
        }
        let top = TOP + H as f32 * CELL + 70.0;
        let start = self.log.len().saturating_sub(LOG_LINES);
        for (i, text) in self.log[start..].iter().enumerate() {
            draw_text(
                text,
                8.0,
                top + i as f32 * 19.0,
                18.0,
                Color::new(0.8, 0.85, 0.9, 1.0),
            );
        }
        let help = if self.script.is_some() {
            "replaying a scenario (keys are off)  V: view"
        } else {
            "move: numpad/hjklyubn/arrows  .: wait  Enter: descend  G: use  Z: zap  T: throw  D: drop  E: equip  Tab: auto  V: view  R: new"
        };
        draw_text(help, 8.0, screen_height() - 8.0, 16.0, GRAY);
    }
}

fn window_conf() -> Conf {
    Conf {
        window_title: "omochabox delve".to_string(),
        window_width: (W as f32 * CELL + 300.0) as i32,
        window_height: (TOP + H as f32 * CELL + 290.0) as i32,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let opts = options();
    let script = read_script(opts.script.as_deref())
        .await
        .map(|(path, source)| load_script(&path, &source));
    let mut app = App::new(opts.seed, opts.auto, script.as_ref());
    loop {
        if let Some((n, path)) = &opts.shot {
            // 画像保存: 1フレーム1手進め、指定の手で保存して終了
            if app.played < *n && app.advance() {
                app.draw();
                next_frame().await;
                continue;
            }
            for _ in 0..2 {
                app.draw();
                next_frame().await;
            }
            app.draw();
            get_screen_data().export_png(path);
            break;
        }
        app.update(get_frame_time().min(0.25));
        app.draw();
        next_frame().await;
    }
}
