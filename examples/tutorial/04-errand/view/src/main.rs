//! 森のおつかいの画面(Macroquad)。ルールのクレート `tutorial-errand` は変えずに、同じ台本を画面で再生する。
//!
//! ここはルールを書かない。シーン(局面)ごとに描き方を切り替えるだけ:
//!   - 村: 長老・店・宿と、勇者の持ち物
//!   - 森: 地図(壁・草むら・入口・ヌシ)と勇者の位置
//!   - 戦闘: 勇者と敵の HP、ヌシの溜め・怒り、ダメージの数字(出来事から作る)
//!
//! 行動駆動のゲームなので時間は進めない。台本は一定の間隔で1手ずつ当てる(間隔は画面の側の都合)。
//!
//! 使い方:
//!   cargo run -p tutorial-errand-view                                                   # 自分で遊ぶ
//!   cargo run -p tutorial-errand-view -- examples/tutorial/04-errand/scenarios/clear.scn  # 台本を再生
//!   cargo run -p tutorial-errand-view -- <台本> --shot 40 out.png                       # 40 手目を画像に保存して終了
//!
//! 操作: Enter = 始める / 村: T 話す・P 薬を買う・S 剣を買う・I 宿・O 森へ
//!       森: 矢印キー 歩く・Q 薬 / 戦闘: A 攻撃・D 防御・Q 薬・X 逃げる / Space = 再生の一時停止 / R = 最初から

use macroquad::prelude::*;
use omochabox_runtime::runtime::{Runtime, ValueRuntime};
use omochabox_runtime::{scenario, Starts};
use tutorial_errand::battle::{self, Battle, Side};
use tutorial_errand::data::{Foe, Item, MAX_HP, MAX_POTIONS};
use tutorial_errand::errand::rules::{Command, Rules};
use tutorial_errand::errand::{End, Errand, Event, Phase, Quest};
use tutorial_errand::field::{self, Dir, Pos, Tile};
use tutorial_errand::narration::ErrandText;

/// 台本の1手の間隔(秒)。
const PLAY_SECONDS: f32 = 0.35;
/// 演出を出しておく秒数。
const FX_SECONDS: f32 = 0.8;
const CELL: f32 = 72.0;
const WIDTH: f32 = 560.0;
const HEIGHT: f32 = 480.0;

const BG: Color = Color::new(0.07, 0.08, 0.08, 1.0);
const GRASS: Color = Color::new(0.20, 0.38, 0.18, 1.0);
const WALL: Color = Color::new(0.10, 0.20, 0.10, 1.0);
const TOWN: Color = Color::new(0.65, 0.50, 0.30, 1.0);
const HERO: Color = Color::new(0.35, 0.65, 0.95, 1.0);
const FOE: Color = Color::new(0.85, 0.35, 0.30, 1.0);

/// ダメージの数字などの演出。出来事から作る(ルールの判断はしない)。
struct Popup {
    text: String,
    at: Vec2,
    color: Color,
    left: f32,
}

struct Options {
    script_path: Option<String>,
    shot: Option<(usize, String)>,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut opts = Options {
        script_path: None,
        shot: None,
    };
    while let Some(arg) = args.next() {
        if arg == "--shot" {
            let n = args
                .next()
                .and_then(|t| t.parse().ok())
                .expect("--shot <手数> <png>");
            let path = args.next().expect("--shot <手数> <png>");
            opts.shot = Some((n, path));
        } else {
            opts.script_path = Some(arg);
        }
    }
    opts
}

/// 台本: 開始局面(`#!from`)と、当てるコマンドの列。
struct Script {
    start: Errand,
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
    let start = match header.from {
        Some((_, name)) => {
            ErrandText::start(&name).unwrap_or_else(|| panic!("{path}: 開始局面 {name} はない"))
        }
        None => Errand::default(),
    };
    // 行動駆動なので、時刻や進め方の行は使わず、コマンドの行だけを順に当てる
    let commands = scenario::parse::<Rules>(source)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .into_iter()
        .filter_map(|line| match line.action {
            scenario::Action::Command(c) => Some((line.number, c)),
            _ => None,
        })
        .collect();
    Script { start, commands }
}

struct App {
    sim: ValueRuntime<Rules>,
    next: usize,
    popups: Vec<Popup>,
    paused: bool,
}

impl App {
    fn new(script: &Script) -> Self {
        App {
            sim: ValueRuntime::from_state(script.start.clone()),
            next: 0,
            popups: Vec::new(),
            paused: false,
        }
    }

    fn command(&mut self, command: Command) {
        let events = self.sim.command(command);
        self.react(&events);
    }

    /// 出来事から演出を作る。
    fn react(&mut self, events: &[Event]) {
        for e in events {
            let popup = match e {
                Event::Battle(battle::Event::Hit { by, damage }) => {
                    let (at, color) = match by {
                        Side::Hero => (foe_box().center(), WHITE),
                        Side::Foe => (hero_box().center(), FOE),
                    };
                    Some((format!("-{damage}"), at, color))
                }
                Event::Battle(battle::Event::Drank { hp }) | Event::Drank { hp } => {
                    Some((format!("HP {hp}"), hero_box().center(), GREEN))
                }
                Event::Battle(battle::Event::Charged) => Some((
                    "CHARGE".into(),
                    foe_box().center() + vec2(0.0, 110.0),
                    YELLOW,
                )),
                Event::Battle(battle::Event::Enraged) => {
                    Some(("ANGRY".into(), foe_box().center() + vec2(0.0, 140.0), RED))
                }
                Event::Ignored { .. } | Event::Battle(battle::Event::Ignored { .. }) => {
                    Some(("(ignored)".into(), vec2(WIDTH / 2.0, HEIGHT - 40.0), GRAY))
                }
                _ => None,
            };
            if let Some((text, at, color)) = popup {
                self.popups.push(Popup {
                    text,
                    at,
                    color,
                    left: FX_SECONDS,
                });
            }
        }
    }

    fn handle_input(&mut self) {
        if is_key_pressed(KeyCode::Space) {
            self.paused = !self.paused;
        }
        let state = self.sim.state();
        let pressed = |k| is_key_pressed(k);
        let command = match state.phase {
            Phase::Ready if pressed(KeyCode::Enter) => Some(Command::Start { seed: 1 }),
            Phase::Town => [
                (KeyCode::T, Command::Talk),
                (KeyCode::P, Command::Buy { item: Item::Potion }),
                (KeyCode::S, Command::Buy { item: Item::Sword }),
                (KeyCode::I, Command::Rest),
                (KeyCode::O, Command::GoOut),
            ]
            .into_iter()
            .find(|(k, _)| pressed(*k))
            .map(|(_, c)| c),
            Phase::Field { .. } => [
                (KeyCode::Up, Command::Walk { dir: Dir::Up }),
                (KeyCode::Down, Command::Walk { dir: Dir::Down }),
                (KeyCode::Left, Command::Walk { dir: Dir::Left }),
                (KeyCode::Right, Command::Walk { dir: Dir::Right }),
                (KeyCode::Q, Command::Potion),
            ]
            .into_iter()
            .find(|(k, _)| pressed(*k))
            .map(|(_, c)| c),
            Phase::Battle { .. } => [
                (KeyCode::A, Command::Attack),
                (KeyCode::D, Command::Defend),
                (KeyCode::Q, Command::Potion),
                (KeyCode::X, Command::Run),
            ]
            .into_iter()
            .find(|(k, _)| pressed(*k))
            .map(|(_, c)| c),
            _ => None,
        };
        if let Some(c) = command {
            self.command(c);
        }
    }

    fn tick_popups(&mut self, dt: f32) {
        for p in &mut self.popups {
            p.left -= dt;
        }
        self.popups.retain(|p| p.left > 0.0);
    }

    fn draw(&self) {
        clear_background(BG);
        let s = self.sim.state();
        match &s.phase {
            Phase::Ready => draw_center("press Enter to start", 28.0, WHITE),
            Phase::Town => draw_town(s),
            Phase::Field { at } => draw_field(s, *at),
            Phase::Battle { battle, .. } => draw_battle(battle),
            Phase::Finished(End::Clear) => draw_center("CLEAR - the village is saved", 28.0, GOLD),
            Phase::Finished(End::GameOver { .. }) => draw_center("GAME OVER", 36.0, FOE),
        }
        draw_hud(s, self.next);
        for p in &self.popups {
            let t = p.left / FX_SECONDS;
            let c = Color::new(p.color.r, p.color.g, p.color.b, t);
            draw_text(&p.text, p.at.x - 20.0, p.at.y - (1.0 - t) * 30.0, 30.0, c);
        }
    }
}

fn draw_center(text: &str, size: f32, color: Color) {
    let m = measure_text(text, None, size as u16, 1.0);
    draw_text(text, (WIDTH - m.width) / 2.0, HEIGHT / 2.0, size, color);
}

fn draw_hud(s: &Errand, played: usize) {
    let h = s.current_hero();
    let quest = match s.quest {
        Quest::NotAsked => "-",
        Quest::Asked => "asked",
        Quest::HaveHerb => "HERB",
        Quest::Done => "done",
    };
    let hud = format!(
        "HP {:>2}/{MAX_HP} gold {:>3} potion {}/{MAX_POTIONS}{} quest {quest} steps {}",
        h.hp,
        h.gold,
        h.potions,
        if h.sword { "  SWORD" } else { "" },
        s.steps
    );
    draw_text(&hud, 12.0, 24.0, 19.0, WHITE);
    draw_text(
        format!("#{played}"),
        WIDTH - 60.0,
        HEIGHT - 12.0,
        18.0,
        GRAY,
    );
}

fn draw_town(s: &Errand) {
    draw_text("VILLAGE", 24.0, 80.0, 36.0, TOWN);
    let places = [
        ("ELDER  [T]", 120.0),
        ("SHOP   [P] potion 8G  [S] sword 25G", 180.0),
        ("INN    [I] 6G", 240.0),
        ("FOREST [O]", 300.0),
    ];
    for (text, y) in places {
        draw_rectangle(24.0, y - 28.0, 12.0, 36.0, TOWN);
        draw_text(text, 48.0, y, 24.0, WHITE);
    }
    if s.quest == Quest::HaveHerb {
        draw_text("bring the herb to the elder!", 24.0, 380.0, 24.0, GOLD);
    }
}

fn draw_field(s: &Errand, at: Pos) {
    let ox = (WIDTH - f32::from(field::W) * CELL) / 2.0;
    let oy = 60.0;
    for y in 0..field::H {
        for x in 0..field::W {
            let p = Pos { x, y };
            let sx = ox + f32::from(x) * CELL;
            let sy = oy + f32::from(field::H - 1 - y) * CELL;
            let color = match field::tile(p) {
                Tile::Wall => WALL,
                Tile::Grass | Tile::Boss => GRASS,
                Tile::Town => TOWN,
            };
            draw_rectangle(sx + 1.0, sy + 1.0, CELL - 2.0, CELL - 2.0, color);
            if field::tile(p) == Tile::Boss && s.quest < Quest::HaveHerb {
                draw_circle(sx + CELL / 2.0, sy + CELL / 2.0, CELL * 0.35, FOE);
            }
            if p == at {
                draw_circle(sx + CELL / 2.0, sy + CELL / 2.0, CELL * 0.25, HERO);
            }
        }
    }
    draw_text(
        "FOREST  [arrows] walk  [Q] potion",
        24.0,
        HEIGHT - 30.0,
        22.0,
        GRAY,
    );
}

fn hero_box() -> Rect {
    Rect::new(60.0, 220.0, 120.0, 120.0)
}

fn foe_box() -> Rect {
    Rect::new(340.0, 120.0, 160.0, 160.0)
}

fn draw_bar(x: f32, y: f32, w: f32, ratio: f32, color: Color) {
    draw_rectangle(x, y, w, 10.0, Color::new(0.0, 0.0, 0.0, 0.6));
    draw_rectangle(x, y, w * ratio, 10.0, color);
}

fn draw_battle(b: &Battle) {
    let def = b.def();
    // 敵の見た目は敵の定義と、溜め・怒りの状態から(ヌシ専用の描き分けは書かない)
    let f = foe_box();
    let size = 0.4 + f32::from(def.hp) / 70.0;
    let color = if b.angry { RED } else { FOE };
    let r = f.w / 2.0 * size;
    draw_circle(f.center().x, f.center().y, r, color);
    if b.charged {
        draw_circle_lines(f.center().x, f.center().y, r + 10.0, 4.0, YELLOW);
    }
    let name = match b.foe {
        Foe::Slime => "SLIME",
        Foe::Wolf => "WOLF",
        Foe::Boss => "FOREST GUARDIAN",
    };
    draw_text(name, f.x, f.y - 30.0, 24.0, WHITE);
    draw_bar(
        f.x,
        f.y - 20.0,
        f.w,
        f32::from(b.foe_hp) / f32::from(def.hp),
        FOE,
    );

    let h = hero_box();
    draw_rectangle(h.x + 30.0, h.y + 20.0, 60.0, 90.0, HERO);
    draw_text("HERO", h.x, h.y - 30.0, 24.0, WHITE);
    draw_bar(
        h.x,
        h.y - 20.0,
        h.w,
        f32::from(b.hero.hp) / f32::from(MAX_HP),
        GREEN,
    );
    let keys = if def.can_run {
        "[A] attack  [D] defend  [Q] potion  [X] run"
    } else {
        "[A] attack  [D] defend  [Q] potion"
    };
    draw_text(keys, 24.0, HEIGHT - 50.0, 22.0, GRAY);
}

fn window_conf() -> Conf {
    Conf {
        window_title: "omochabox tutorial: errand".to_string(),
        window_width: WIDTH as i32,
        window_height: HEIGHT as i32,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let opts = options();
    let script = read_script(opts.script_path.as_deref())
        .await
        .map(|(path, source)| load_script(&path, &source))
        .unwrap_or_else(|| Script {
            start: Errand::default(),
            commands: Vec::new(),
        });
    let mut app = App::new(&script);
    let mut acc = 0.0f32;

    loop {
        if let Some((n, path)) = &opts.shot {
            // 画像保存モード: 1フレーム1手で進め、指定の手数で保存して終了
            if app.next < *n && app.next < script.commands.len() {
                // 演出は1手ごとに消し、保存する手の演出だけを残す
                app.popups.clear();
                app.command(script.commands[app.next].1.clone());
                app.next += 1;
            } else {
                app.draw();
                get_screen_data().export_png(path);
                break;
            }
            app.draw();
            next_frame().await;
            continue;
        }

        app.handle_input();
        if is_key_pressed(KeyCode::R) {
            app = App::new(&script);
            acc = 0.0;
        }
        let dt = get_frame_time().min(0.25);
        if !app.paused && app.next < script.commands.len() {
            acc += dt;
            if acc >= PLAY_SECONDS {
                acc = 0.0;
                let (line, command) = script.commands[app.next].clone();
                tell_line(line);
                app.command(command);
                app.next += 1;
            }
        }
        app.tick_popups(dt);
        app.draw();
        next_frame().await;
    }
}
