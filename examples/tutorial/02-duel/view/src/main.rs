//! 伏せて出す数字の勝負の画面(Macroquad)。ルールのクレート `tutorial-duel` は変えずに、遊ぶ・台本を再生する。
//!
//! ここはルールを書かない。描くのは**見る人の見え方**(`duel::view`)だけ:
//!   - 自分で遊ぶとき: 自分は p1。相手(p2)は手札からでたらめに出す(画面の側の相手役。ルールではない)
//!   - 台本を再生するとき: 台本の `#!as`(なければ審判)から見る
//!   - V で見る人を 審判 → p1 → p2 → 観戦者 と切り替える(開く前の札の見え方が変わる)
//!
//! 2人とも出したら、少し待ってから1ステップ進めて開く(待つ長さは画面の側の都合)。
//!
//! 使い方:
//!   cargo run -p tutorial-duel-view                                                  # 自分で遊ぶ
//!   cargo run -p tutorial-duel-view -- examples/tutorial/02-duel/scenarios/match.scn  # 台本を再生
//!   cargo run -p tutorial-duel-view -- <台本> --shot 6 out.png                       # 6 手目を画像に保存して終了
//!
//! 操作: Enter = 始める / 1〜8 = 札を出す / V = 見る人 / Space = 再生の一時停止 / R = 最初から

use std::str::FromStr;

use macroquad::prelude::*;
use omochabox::Rng;
use omochabox_runtime::runtime::{Runtime, ValueRuntime};
use omochabox_runtime::scenario;
use tutorial_duel::duel::rules::{Command, Rules};
use tutorial_duel::duel::{view, Card, Duel, Event, Phase, Played, Role, Seat, View, MAX_CARD};

/// 台本の1手の間隔(秒)。
const PLAY_SECONDS: f32 = 0.5;
/// 2人とも出してから開くまで(秒)。
const REVEAL_SECONDS: f32 = 0.6;
/// 相手役が出すまで(秒)。
const THINK_SECONDS: f32 = 0.7;
const WIDTH: f32 = 640.0;
const HEIGHT: f32 = 480.0;
const CARD_W: f32 = 44.0;
const CARD_H: f32 = 62.0;

const BG: Color = Color::new(0.08, 0.10, 0.12, 1.0);
const FACE: Color = Color::new(0.92, 0.90, 0.84, 1.0);
const BACK: Color = Color::new(0.30, 0.35, 0.65, 1.0);
const PRIZE: Color = Color::new(0.95, 0.78, 0.30, 1.0);
const P1: Color = Color::new(0.35, 0.65, 0.95, 1.0);
const P2: Color = Color::new(0.95, 0.45, 0.40, 1.0);

/// 見る人(`None` は審判)。
const VIEWERS: [Option<Role>; 4] = [
    None,
    Some(Role::Seat(Seat::P1)),
    Some(Role::Seat(Seat::P2)),
    Some(Role::Spectator),
];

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

/// 台本: 見る人(`#!as`)と、当てるコマンドの列。開く `step` は画面が自分で入れる。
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
    // `scenario::commands` は `advance` / `step until` を含む台本を読めない(ステップ数が状態で決まるため)。
    // この画面は2人がそろったら自分で開くので、コマンドの行だけを取り出す
    let commands = scenario::parse::<Rules>(source)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .into_iter()
        .filter_map(|line| match line.action {
            scenario::Action::Command(c) => Some((line.number, c)),
            _ => None,
        })
        .collect();
    Script { viewer, commands }
}

/// 最後に開いた回(出来事から作る)。
struct Reveal {
    p1: Card,
    p2: Card,
    text: String,
}

struct App {
    sim: ValueRuntime<Rules>,
    viewer: usize,
    /// 台本の次の手(自分で遊ぶときは使わない)
    next: usize,
    paused: bool,
    /// 2人とも出してからの時間
    waiting: f32,
    /// 相手役が考えている時間
    thinking: f32,
    rng: Rng,
    last: Option<Reveal>,
}

impl App {
    fn new(viewer: Option<Role>) -> Self {
        App {
            sim: ValueRuntime::from_state(Duel::default()),
            viewer: VIEWERS.iter().position(|v| *v == viewer).unwrap_or(0),
            next: 0,
            paused: false,
            waiting: 0.0,
            thinking: 0.0,
            rng: Rng::new(42),
            last: None,
        }
    }

    fn command(&mut self, command: Command) {
        let events = self.sim.command(command);
        self.react(&events);
    }

    /// 2人とも出していれば、1ステップ進めて開く。
    fn reveal(&mut self) {
        let events = self.sim.step();
        self.react(&events);
        self.waiting = 0.0;
    }

    fn react(&mut self, events: &[Event]) {
        for e in events {
            match e {
                Event::Revealed { p1, p2 } => {
                    self.last = Some(Reveal {
                        p1: *p1,
                        p2: *p2,
                        text: String::new(),
                    })
                }
                Event::Won { seat, points } => {
                    if let Some(r) = &mut self.last {
                        r.text = format!("{seat} +{points}");
                    }
                }
                Event::Tied { carry } => {
                    if let Some(r) = &mut self.last {
                        r.text = format!("tie - carry {carry}");
                    }
                }
                Event::Started { .. } => self.last = None,
                _ => {}
            }
        }
    }

    /// 自分で遊ぶ: 自分は p1、相手役は p2。
    fn handle_input(&mut self, dt: f32) {
        let s = self.sim.state().clone();
        match s.phase {
            Phase::Ready if is_key_pressed(KeyCode::Enter) => {
                let seed = self.rng.below(1000);
                self.command(Command::Start { seed });
            }
            Phase::Bidding => {
                if s.played[Seat::P1.index()].is_none() {
                    let keys = [
                        KeyCode::Key1,
                        KeyCode::Key2,
                        KeyCode::Key3,
                        KeyCode::Key4,
                        KeyCode::Key5,
                        KeyCode::Key6,
                        KeyCode::Key7,
                        KeyCode::Key8,
                    ];
                    for (k, n) in keys.into_iter().zip(1..=MAX_CARD) {
                        if is_key_pressed(k) {
                            let card = Card::new(n).expect("1〜8");
                            self.command(Command::Play {
                                seat: Seat::P1,
                                card,
                            });
                        }
                    }
                }
                // 相手役は自分の見え方だけから、手札をでたらめに出す
                if s.played[Seat::P2.index()].is_none() {
                    self.thinking += dt;
                    if self.thinking >= THINK_SECONDS {
                        self.thinking = 0.0;
                        let v = view(&s, Some(Role::Seat(Seat::P2)));
                        let hand: Vec<Card> =
                            v.seats[Seat::P2.index()].unrevealed.cards().collect();
                        let card = hand[self.rng.index(hand.len())];
                        self.command(Command::Play {
                            seat: Seat::P2,
                            card,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    /// 2人とも出していたら、少し待って開く(遊ぶときも再生のときも)。
    fn tick_reveal(&mut self, dt: f32) {
        if self.sim.state().both_played() {
            self.waiting += dt;
            if self.waiting >= REVEAL_SECONDS {
                self.reveal();
            }
        }
    }

    fn draw(&self, playing: bool) {
        clear_background(BG);
        let role = VIEWERS[self.viewer];
        let v = view(self.sim.state(), role);
        let who = match role {
            None => "referee".to_string(),
            Some(r) => r.to_string(),
        };
        draw_text(format!("viewer: {who}  [V]"), 12.0, 24.0, 20.0, GRAY);
        match v.phase {
            Phase::Ready => {
                let t = if playing {
                    "press Enter to start (you are p1)"
                } else {
                    "replaying script..."
                };
                draw_center(t, HEIGHT / 2.0, 26.0, WHITE);
                return;
            }
            Phase::Bidding => draw_prize(&v),
            Phase::Finished => {
                let [a, b] = [v.seats[0].score, v.seats[1].score];
                let t = match a.cmp(&b) {
                    std::cmp::Ordering::Greater => "p1 wins",
                    std::cmp::Ordering::Less => "p2 wins",
                    std::cmp::Ordering::Equal => "draw",
                };
                draw_center(t, 240.0, 40.0, PRIZE);
            }
        }
        draw_seat(&v, Seat::P1, 330.0, P1);
        draw_seat(&v, Seat::P2, 60.0, P2);
        if let Some(r) = &self.last {
            let t = format!("last: p1 {} vs p2 {}  {}", r.p1, r.p2, r.text);
            draw_text(&t, 330.0, 232.0, 22.0, WHITE);
        }
        if playing && v.phase == Phase::Bidding {
            draw_text("[1]-[8] play a card", 12.0, HEIGHT - 12.0, 20.0, GRAY);
        }
    }
}

fn draw_center(text: &str, y: f32, size: f32, color: Color) {
    let m = measure_text(text, None, size as u16, 1.0);
    draw_text(text, (WIDTH - m.width) / 2.0, y, size, color);
}

fn draw_card(x: f32, y: f32, face: Option<Card>, color: Color) {
    match face {
        Some(c) => {
            draw_rectangle(x, y, CARD_W, CARD_H, FACE);
            draw_rectangle_lines(x, y, CARD_W, CARD_H, 3.0, color);
            draw_text(c.to_string(), x + 13.0, y + 42.0, 34.0, BLACK);
        }
        None => {
            draw_rectangle(x, y, CARD_W, CARD_H, BACK);
            draw_rectangle_lines(x, y, CARD_W, CARD_H, 3.0, color);
            draw_text("?", x + 14.0, y + 42.0, 34.0, WHITE);
        }
    }
}

fn draw_prize(v: &View) {
    draw_text(format!("round {}", v.round), 40.0, 232.0, 26.0, WHITE);
    draw_card(170.0, 194.0, v.prize, PRIZE);
    if v.carry > 0 {
        draw_text(format!("+ carry {}", v.carry), 225.0, 232.0, 22.0, PRIZE);
    }
}

fn draw_seat(v: &View, seat: Seat, y: f32, color: Color) {
    let sv = &v.seats[seat.index()];
    draw_text(format!("{seat}  {} pt", sv.score), 40.0, y, 24.0, color);
    // まだ開いていない札(見えている数だけ並べる。ほかの役割には、伏せた札も混ざって見える)
    let mut x = 40.0;
    for c in sv.unrevealed.cards() {
        draw_card(x, y + 12.0, Some(c), color);
        x += CARD_W + 6.0;
    }
    let played = match sv.played {
        Played::No => return,
        Played::Hidden => None,
        Played::Shown(c) => Some(c),
    };
    draw_text("played", 500.0, y, 20.0, GRAY);
    draw_card(520.0, y + 12.0, played, color);
}

fn window_conf() -> Conf {
    Conf {
        window_title: "omochabox tutorial: duel".to_string(),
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
        .map(|(path, source)| load_script(&path, &source));
    let start_viewer = match &script {
        Some(s) => s.viewer,
        None => Some(Role::Seat(Seat::P1)),
    };
    let mut app = App::new(start_viewer);
    let mut acc = 0.0f32;

    loop {
        if let (Some((n, path)), Some(script)) = (&opts.shot, &script) {
            // 画像保存モード: 1フレーム1手で進め(2人とも出したらすぐ開く)、指定の手数で保存して終了
            if app.next < *n && app.next < script.commands.len() {
                app.command(script.commands[app.next].1.clone());
                app.next += 1;
                if app.sim.state().both_played() && app.next < *n {
                    app.reveal();
                }
            } else {
                app.draw(false);
                get_screen_data().export_png(path);
                break;
            }
            app.draw(false);
            next_frame().await;
            continue;
        }

        let dt = get_frame_time().min(0.25);
        if is_key_pressed(KeyCode::V) {
            app.viewer = (app.viewer + 1) % VIEWERS.len();
        }
        if is_key_pressed(KeyCode::Space) {
            app.paused = !app.paused;
        }
        if is_key_pressed(KeyCode::R) {
            let viewer = VIEWERS[app.viewer];
            app = App::new(viewer);
            acc = 0.0;
        }
        match &script {
            None => app.handle_input(dt),
            Some(script) => {
                if !app.paused && app.next < script.commands.len() && !app.sim.state().both_played()
                {
                    acc += dt;
                    if acc >= PLAY_SECONDS {
                        acc = 0.0;
                        let (line, command) = script.commands[app.next].clone();
                        tell_line(line);
                        app.command(command);
                        app.next += 1;
                    }
                }
            }
        }
        if !app.paused {
            app.tick_reveal(dt);
        }
        app.draw(script.is_none());
        next_frame().await;
    }
}
