//! 封をした入札の競りの画面(Macroquad)。ルールのクレート `tutorial-auction` は変えずに、遊ぶ・台本を再生する。
//!
//! ここはルールを書かない。描くのは**見る人の見え方**(`auction::view`)だけ:
//!   - 自分で遊ぶとき: 自分は p1。ほかの席は画面の側の相手役で、見積もりの近くをでたらめに入札する(ルールではない)
//!   - 台本を再生するとき: 台本の `#!as`(なければ審判)から見る
//!   - V で見る人を 審判 → p1 → … → 観戦者 と切り替える(人数で変わる)
//!
//! 全員が入札したら、少し待ってから1ステップ進めて開く(待つ長さは画面の側の都合)。
//!
//! 使い方:
//!   cargo run -p tutorial-auction-view [-- --players 3〜5]                                   # 自分で遊ぶ(既定 4人)
//!   cargo run -p tutorial-auction-view -- examples/tutorial/03-auction/scenarios/match5.scn  # 台本を再生
//!   cargo run -p tutorial-auction-view -- <台本> --shot 6 out.png                           # 6 手目を画像に保存して終了
//!
//! 操作: Enter = 始める / 数字 = 額を打つ・Enter = 入札(0 は見送り)・Backspace = 消す / V = 見る人 / Space = 再生の一時停止 / R = 最初から

use std::str::FromStr;

use macroquad::prelude::*;
use omochabox::Rng;
use omochabox_runtime::runtime::{Runtime, ValueRuntime};
use omochabox_runtime::scenario;
use tutorial_auction::auction::rules::{Command, Rules};
use tutorial_auction::auction::{view, Auction, Event, Phase, Role, Seat, View};

/// 台本の1手の間隔(秒)。
const PLAY_SECONDS: f32 = 0.4;
/// 全員が入札してから開くまで(秒)。
const REVEAL_SECONDS: f32 = 0.6;
/// 相手役が1人入札するまで(秒)。
const THINK_SECONDS: f32 = 0.4;
const WIDTH: f32 = 720.0;
const HEIGHT: f32 = 520.0;

const BG: Color = Color::new(0.09, 0.08, 0.11, 1.0);
const GOLD: Color = Color::new(0.95, 0.78, 0.30, 1.0);
const SEAT_COLORS: [Color; 5] = [
    Color::new(0.35, 0.65, 0.95, 1.0),
    Color::new(0.95, 0.45, 0.40, 1.0),
    Color::new(0.45, 0.85, 0.50, 1.0),
    Color::new(0.85, 0.60, 0.95, 1.0),
    Color::new(0.95, 0.75, 0.45, 1.0),
];

struct Options {
    script_path: Option<String>,
    shot: Option<(usize, String)>,
    players: u8,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut opts = Options {
        script_path: None,
        shot: None,
        players: 4,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--shot" => {
                let n = args
                    .next()
                    .and_then(|t| t.parse().ok())
                    .expect("--shot <手数> <png>");
                let path = args.next().expect("--shot <手数> <png>");
                opts.shot = Some((n, path));
            }
            "--players" => {
                opts.players = args
                    .next()
                    .and_then(|t| t.parse().ok())
                    .expect("--players <3〜5>");
            }
            _ => opts.script_path = Some(arg),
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
    // `advance` / `step until` を含む台本なので、`scenario::commands` ではなくコマンドの行だけを取り出す(第2回と同じ)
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

struct App {
    sim: ValueRuntime<Rules>,
    /// 見る人(`None` は審判)
    viewer: Option<Role>,
    next: usize,
    paused: bool,
    waiting: f32,
    thinking: f32,
    typed: String,
    rng: Rng,
    /// 最後に開いた品の結果(出来事から作る)
    last: String,
}

impl App {
    fn new(viewer: Option<Role>) -> Self {
        App {
            sim: ValueRuntime::from_state(Auction::default()),
            viewer,
            next: 0,
            paused: false,
            waiting: 0.0,
            thinking: 0.0,
            typed: String::new(),
            rng: Rng::new(7),
            last: String::new(),
        }
    }

    fn command(&mut self, command: Command) {
        let events = self.sim.command(command);
        self.react(&events);
    }

    fn reveal(&mut self) {
        let events = self.sim.step();
        self.react(&events);
        self.waiting = 0.0;
    }

    /// 出来事から結果の1行を作る(見る人に見えるものだけ)。
    fn react(&mut self, events: &[Event]) {
        for e in events {
            match e {
                Event::Sold { round, seat, price } => {
                    self.last = format!("lot {round}: {seat} won for {price}")
                }
                Event::Unsold { round } => self.last = format!("lot {round}: unsold"),
                Event::Appraised { seat, value } if self.sees(*seat) => {
                    self.last.push_str(&format!(" (worth {value})"))
                }
                Event::Started { .. } => self.last.clear(),
                _ => {}
            }
        }
    }

    fn sees(&self, seat: Seat) -> bool {
        match self.viewer {
            None => true,
            Some(Role::Seat(s)) => s == seat,
            Some(Role::Spectator) => false,
        }
    }

    /// 見る人を 審判 → p1 → … → 観戦者 → 審判 と回す。
    fn next_viewer(&mut self) {
        let players = self.sim.state().players.max(1);
        self.viewer = match self.viewer {
            None => Some(Role::Seat(Seat(0))),
            Some(Role::Seat(s)) if s.0 + 1 < players => Some(Role::Seat(Seat(s.0 + 1))),
            Some(Role::Seat(_)) => Some(Role::Spectator),
            Some(Role::Spectator) => None,
        };
    }

    /// 自分で遊ぶ: 自分は p1、ほかの席は相手役。
    fn handle_input(&mut self, dt: f32, players: u8) {
        let s = self.sim.state().clone();
        match s.phase {
            Phase::Ready if is_key_pressed(KeyCode::Enter) => {
                let seed = self.rng.below(1000);
                self.command(Command::Start { players, seed });
            }
            Phase::Bidding => {
                if s.bids[0].is_none() {
                    while let Some(c) = get_char_pressed() {
                        if c.is_ascii_digit() && self.typed.len() < 2 {
                            self.typed.push(c);
                        }
                    }
                    if is_key_pressed(KeyCode::Backspace) {
                        self.typed.pop();
                    }
                    if is_key_pressed(KeyCode::Enter) && !self.typed.is_empty() {
                        let amount = self.typed.parse().unwrap_or(0);
                        self.typed.clear();
                        self.command(Command::Bid {
                            seat: Seat(0),
                            amount,
                        });
                    }
                }
                // 相手役は自分の見え方だけから、見積もりの近くをでたらめに入札する
                let others: Vec<Seat> = s.waiting().into_iter().filter(|x| x.0 != 0).collect();
                if let Some(&seat) = others.first() {
                    self.thinking += dt;
                    if self.thinking >= THINK_SECONDS {
                        self.thinking = 0.0;
                        let v = view(&s, Some(Role::Seat(seat)));
                        let est = u64::from(v.estimate.unwrap_or(0));
                        let amount =
                            (self.rng.below(est + 4) as u32).min(v.seats[seat.index()].coins);
                        self.command(Command::Bid { seat, amount });
                    }
                }
            }
            _ => {}
        }
    }

    fn tick_reveal(&mut self, dt: f32) {
        if self.sim.state().all_bid() {
            self.waiting += dt;
            if self.waiting >= REVEAL_SECONDS {
                self.reveal();
            }
        }
    }

    fn draw(&self, playing: bool) {
        clear_background(BG);
        let v = view(self.sim.state(), self.viewer);
        let who = self.viewer.map_or("referee".to_string(), |r| r.to_string());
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
            Phase::Bidding => {
                let est = v.estimate.map_or("-".into(), |e| e.to_string());
                draw_text(
                    format!("lot {} / 6   estimate {est}", v.round),
                    40.0,
                    70.0,
                    30.0,
                    GOLD,
                );
            }
            Phase::Finished => {
                draw_text("finished", 40.0, 70.0, 30.0, GOLD);
            }
        }
        draw_text(&self.last, 40.0, 105.0, 22.0, WHITE);
        draw_seats(&v);
        if playing && v.phase == Phase::Bidding && !v.seats[0].has_bid {
            let t = format!("your bid: {}_   [0-9] [Enter] (0 = pass)", self.typed);
            draw_text(&t, 40.0, HEIGHT - 20.0, 22.0, GRAY);
        }
    }
}

fn draw_center(text: &str, y: f32, size: f32, color: Color) {
    let m = measure_text(text, None, size as u16, 1.0);
    draw_text(text, (WIDTH - m.width) / 2.0, y, size, color);
}

fn draw_seats(v: &View) {
    let rank = |seat: Seat| {
        // 決着の後は合計が全員に見えるので、順位(同点は同じ順位)を出す
        let t = v.seats[seat.index()].total?;
        let better = v.seats.iter().filter(|o| o.total > Some(t)).count();
        (v.phase == Phase::Finished).then_some(better + 1)
    };
    for (k, sv) in v.seats.iter().enumerate() {
        let y = 150.0 + k as f32 * 64.0;
        let color = SEAT_COLORS[k];
        draw_rectangle(30.0, y - 22.0, 6.0, 52.0, color);
        draw_text(sv.seat.to_string(), 46.0, y, 28.0, color);
        draw_text(format!("coins {}", sv.coins), 100.0, y, 22.0, WHITE);
        let bid = match (sv.has_bid, sv.bid) {
            (false, _) => "...".to_string(),
            (true, Some(b)) => format!("bid {b}"),
            (true, None) => "bid ?".to_string(),
        };
        if v.phase == Phase::Bidding {
            draw_text(&bid, 230.0, y, 22.0, if sv.has_bid { GOLD } else { GRAY });
        }
        if let Some(t) = sv.total {
            let r = rank(sv.seat).map_or(String::new(), |r| format!("  #{r}"));
            draw_text(format!("total {t}{r}"), 520.0, y, 22.0, WHITE);
        }
        // 落札した品: 見積もりと、見えるなら値打ち
        let mut x = 100.0;
        for (est, val) in &sv.won {
            let t = match val {
                Some(v) => format!("[{est}->{v}]"),
                None => format!("[{est}->?]"),
            };
            draw_text(&t, x, y + 24.0, 18.0, GRAY);
            x += 70.0;
        }
    }
}

fn window_conf() -> Conf {
    Conf {
        window_title: "omochabox tutorial: auction".to_string(),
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
        None => Some(Role::Seat(Seat(0))),
    };
    let mut app = App::new(start_viewer);
    let mut acc = 0.0f32;

    loop {
        if let (Some((n, path)), Some(script)) = (&opts.shot, &script) {
            // 画像保存モード: 1フレーム1手で進め(全員が入札したらすぐ開く)、指定の手数で保存して終了
            if app.next < *n && app.next < script.commands.len() {
                app.command(script.commands[app.next].1.clone());
                app.next += 1;
                if app.sim.state().all_bid() && app.next < *n {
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
            app.next_viewer();
        }
        if is_key_pressed(KeyCode::Space) {
            app.paused = !app.paused;
        }
        if is_key_pressed(KeyCode::R) {
            app = App::new(app.viewer);
            acc = 0.0;
        }
        match &script {
            None => app.handle_input(dt, opts.players),
            Some(script) => {
                if !app.paused && app.next < script.commands.len() && !app.sim.state().all_bid() {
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
