//! 2人の陣取りの画面(Macroquad)。ルールのクレート `tutorial-paint` は変えずに、2人で遊ぶ・台本を再生する。
//!
//! 同じプロセスの中で2人の参加者(`Lockstep`)を `Loopback` でつなぎ、それぞれのキー入力を自分の参加者から
//! 出す。画面は p1 の参加者の状態を描き、2人の状態ハッシュが揃っているか(ずれ)を HUD に出す。
//! ルール・通信・画面の3層が分かれていることが、そのまま見える形にしている。
//!
//! やることは画面の側の都合だけ:
//!   1. 固定ティック(10Hz)で、2人の参加者を1ティックずつ進める(`end_turn` → `poll` → `try_advance`)
//!   2. 前ティックと今ティックの筆の位置を補間して描く
//!   3. キー入力を自分の席のコマンドに変える
//!
//! 使い方:
//!   cargo run -p tutorial-paint-view                                                 # 2人で遊ぶ
//!   cargo run -p tutorial-paint-view -- examples/tutorial/05-paint/scenarios/match.scn  # 台本を再生
//!   cargo run -p tutorial-paint-view -- <台本> --shot 300 out.png                     # 300 ティック目を画像に保存して終了
//!
//! 操作: Enter = 始める / p1: WASD・左 Shift でダッシュ / p2: 矢印キー・右 Shift でダッシュ /
//!       Space = 一時停止 / R = 最初から

use macroquad::prelude::*;
use omochabox_runtime::net::{Lockstep, Loopback};
use omochabox_runtime::scenario;
use omochabox_runtime::sync::PlayerId;
use omochabox_runtime::{Runtime, ValueRuntime};
use tutorial_paint::paint::rules::{Command, Rules};
use tutorial_paint::paint::{Cell, Dir, Paint, Phase, Pos, Seat, GAME_TICKS, H, W};

/// 1ティックの実時間(10Hz)。
const TICK_SECONDS: f32 = 0.1;
const CELL: f32 = 40.0;
const TOP: f32 = 44.0;
const LEFT: f32 = 20.0;

const EMPTY: Color = Color::new(0.14, 0.15, 0.16, 1.0);
const ROCK: Color = Color::new(0.35, 0.33, 0.30, 1.0);
const COLORS: [Color; 2] = [
    Color::new(0.95, 0.45, 0.35, 1.0),
    Color::new(0.35, 0.60, 0.95, 1.0),
];

type Peer = Lockstep<Rules, ValueRuntime<Rules>, Loopback>;

struct Options {
    script_path: Option<String>,
    shot: Option<(u64, String)>,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut opts = Options {
        script_path: None,
        shot: None,
    };
    while let Some(arg) = args.next() {
        if arg == "--shot" {
            let tick = args
                .next()
                .and_then(|t| t.parse().ok())
                .expect("--shot <ティック> <png>");
            let path = args.next().expect("--shot <ティック> <png>");
            opts.shot = Some((tick, path));
        } else {
            opts.script_path = Some(arg);
        }
    }
    opts
}

/// コマンドを出す参加者(席のコマンドはその席、`start` は p1)。
fn owner(c: &Command) -> usize {
    match c {
        Command::Steer { seat, .. } | Command::Dash { seat } => seat.index(),
        Command::Start { .. } => 0,
    }
}

struct App {
    peers: Vec<Peer>,
    prev: Paint,
    script: Vec<Cue>,
    next_script: usize,
    /// 入力をためておき、次のティックの頭で出す(1ティックに何回押しても、出すのは最後の向き)
    pending: [Vec<Command>; 2],
    paused: bool,
}

impl App {
    fn new(script: Vec<Cue>) -> Self {
        let ids = [PlayerId(1), PlayerId(2)];
        let peers = Loopback::group(2)
            .into_iter()
            .zip(ids)
            .map(|(net, me)| Lockstep::new(ValueRuntime::default(), net, me, &ids))
            .collect();
        App {
            peers,
            prev: Paint::default(),
            script,
            next_script: 0,
            pending: [Vec::new(), Vec::new()],
            paused: false,
        }
    }

    fn state(&self) -> &Paint {
        self.peers[0].runtime().state()
    }

    /// 1ティック: 台本・入力のコマンドをそれぞれの参加者から出し、2人そろって進める。
    fn step(&mut self) {
        let tick = self.peers[0].runtime().tick();
        while let Some(cue) = self.script.get(self.next_script) {
            if cue.tick > tick {
                break;
            }
            tell_line(cue.line);
            if let Some(c) = &cue.command {
                self.pending[owner(c)].push(c.clone());
            }
            self.next_script += 1;
        }
        for (i, peer) in self.peers.iter_mut().enumerate() {
            for c in self.pending[i].drain(..) {
                peer.command(c);
            }
            peer.end_turn();
        }
        for peer in &mut self.peers {
            peer.poll();
        }
        self.prev = self.state().clone();
        for peer in &mut self.peers {
            peer.try_advance();
        }
        for peer in &mut self.peers {
            peer.poll();
        }
    }

    fn handle_input(&mut self) {
        if is_key_pressed(KeyCode::Space) {
            self.paused = !self.paused;
        }
        if is_key_pressed(KeyCode::Enter) && self.state().phase == Phase::Ready {
            self.pending[0].push(Command::Start { seed: 1 });
        }
        let keys = [
            (
                Seat::P1,
                [KeyCode::W, KeyCode::S, KeyCode::A, KeyCode::D],
                KeyCode::LeftShift,
            ),
            (
                Seat::P2,
                [KeyCode::Up, KeyCode::Down, KeyCode::Left, KeyCode::Right],
                KeyCode::RightShift,
            ),
        ];
        for (seat, dirs, dash) in keys {
            for (k, dir) in dirs
                .into_iter()
                .zip([Dir::Up, Dir::Down, Dir::Left, Dir::Right])
            {
                if is_key_pressed(k) {
                    self.pending[seat.index()].push(Command::Steer { seat, dir });
                }
            }
            if is_key_pressed(dash) {
                self.pending[seat.index()].push(Command::Dash { seat });
            }
        }
    }

    fn draw(&self, alpha: f32) {
        clear_background(Color::new(0.06, 0.06, 0.07, 1.0));
        let s = self.state();
        let screen = |x: f32, y: f32| vec2(LEFT + x * CELL, TOP + (f32::from(H - 1) - y) * CELL);
        for y in 0..H {
            for x in 0..W {
                let color = match s.cell(Pos { x, y }) {
                    Cell::Empty => EMPTY,
                    Cell::Rock => ROCK,
                    Cell::Painted(seat) => {
                        let c = COLORS[seat.index()];
                        Color::new(c.r * 0.55, c.g * 0.55, c.b * 0.55, 1.0)
                    }
                };
                let p = screen(f32::from(x), f32::from(y));
                draw_rectangle(p.x + 1.0, p.y + 1.0, CELL - 2.0, CELL - 2.0, color);
            }
        }
        if s.phase != Phase::Ready {
            for seat in Seat::BOTH {
                let now = s.brush(seat).at;
                let before = self.prev.brush(seat).at;
                let (bx, by) = (f32::from(before.x), f32::from(before.y));
                let (nx, ny) = (f32::from(now.x), f32::from(now.y));
                let p = screen(bx + (nx - bx) * alpha, by + (ny - by) * alpha);
                let b = s.brush(seat);
                draw_circle(
                    p.x + CELL / 2.0,
                    p.y + CELL / 2.0,
                    CELL * 0.35,
                    COLORS[seat.index()],
                );
                if b.dash > 0 {
                    draw_circle_lines(p.x + CELL / 2.0, p.y + CELL / 2.0, CELL * 0.48, 3.0, WHITE);
                }
            }
        }
        // HUD(既定フォントは英数字のみ)
        let synced = if self.peers.iter().all(|p| p.desync().is_none())
            && self.peers[1].runtime().state() == s
        {
            "in sync"
        } else {
            "DESYNC"
        };
        let phase = match s.phase {
            Phase::Ready => "press Enter".to_string(),
            Phase::Playing => format!("time {:>3}", GAME_TICKS - s.tick),
            Phase::Finished => match s.count(Seat::P1).cmp(&s.count(Seat::P2)) {
                std::cmp::Ordering::Greater => "P1 WINS".into(),
                std::cmp::Ordering::Less => "P2 WINS".into(),
                std::cmp::Ordering::Equal => "DRAW".into(),
            },
        };
        let pause = if self.paused { "  [PAUSED]" } else { "" };
        let hud = format!(
            "P1 {:>3}  P2 {:>3}   {phase}   peers: {synced}{pause}",
            s.count(Seat::P1),
            s.count(Seat::P2)
        );
        draw_text(&hud, LEFT, 30.0, 24.0, WHITE);
    }
}

/// 台本の1行。コマンドのない行(`step` など)も、どこまで進んだかを伝えるために残す。
#[derive(Clone)]
struct Cue {
    /// このティックに達してから行う
    tick: u64,
    /// 台本の行番号
    line: usize,
    command: Option<Command>,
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

/// 台本のコマンドと、当てるティック。`step until` / `advance` は長さが状態で決まるので、その前までを再生する。
/// 台本の何行目を実行しているかを、ブラウザのページに伝える(`playground/src/game.js` が受け取る)。
/// 手元で動かすときは何もしない。
fn tell_line(line: usize) {
    if cfg!(target_arch = "wasm32") {
        info!("scenario line {}", line);
    }
}

fn load_script(path: &str, source: &str) -> Vec<Cue> {
    let mut cues = Vec::new();
    let mut tick = 0;
    for line in scenario::parse::<Rules>(source).unwrap_or_else(|e| panic!("{path}: {e}")) {
        if let Some(at) = line.at {
            tick = tick.max(at);
        }
        let (command, steps) = match line.action {
            scenario::Action::Command(c) => (Some(c), 0),
            scenario::Action::Step(n) => (None, n),
            scenario::Action::Show => (None, 0),
            _ => break,
        };
        cues.push(Cue {
            tick,
            line: line.number,
            command,
        });
        tick += steps;
    }
    cues
}

fn window_conf() -> Conf {
    Conf {
        window_title: "omochabox tutorial: paint".to_string(),
        window_width: (LEFT * 2.0 + f32::from(W) * CELL) as i32,
        window_height: (TOP + f32::from(H) * CELL + 20.0) as i32,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let opts = options();
    let script = read_script(opts.script_path.as_deref())
        .await
        .map(|(path, source)| load_script(&path, &source))
        .unwrap_or_default();
    let mut app = App::new(script.clone());
    let mut acc = 0.0f32;

    loop {
        if let Some((tick, path)) = &opts.shot {
            if app.peers[0].runtime().tick() < *tick {
                app.step();
            } else {
                app.draw(1.0);
                get_screen_data().export_png(path);
                break;
            }
            app.draw(1.0);
            next_frame().await;
            continue;
        }

        app.handle_input();
        if is_key_pressed(KeyCode::R) {
            app = App::new(script.clone());
            acc = 0.0;
        }
        if !app.paused {
            acc += get_frame_time().min(0.25);
            while acc >= TICK_SECONDS {
                app.step();
                acc -= TICK_SECONDS;
            }
        }
        app.draw(if app.paused { 1.0 } else { acc / TICK_SECONDS });
        next_frame().await;
    }
}
