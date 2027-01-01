//! かえるの川わたりの画面(Macroquad)。ルールのクレート `tutorial-frog` は変えずに、同じ台本を画面で再生する。
//!
//! ここはルールを書かない。やることは3つだけ:
//!   1. 固定ティック(10Hz)でランタイムを進める(画面のフレームレートとは独立)
//!   2. 前ティックと今ティックの状態を補間して描く(列の動き・かえるの跳び)
//!   3. 出来事(死んだ・巣をうめた)から演出を作る / キー入力をコマンドに変える
//!
//! 使い方:
//!   cargo run -p tutorial-frog-view                                                # 自分で遊ぶ
//!   cargo run -p tutorial-frog-view -- examples/tutorial/01-frog/scenarios/clear.scn  # 台本を再生
//!   cargo run -p tutorial-frog-view -- <台本> --shot 120 out.png                   # 120 ティック目を画像に保存して終了
//!
//! 操作: 矢印キー / WASD = 跳ぶ / Enter = 始める / Space = 一時停止 / R = 最初から

use macroquad::prelude::*;
use omochabox_runtime::runtime::{Runtime, ValueRuntime};
use omochabox_runtime::scenario;
use tutorial_frog::frog::data::{lane_at, nest_at, LaneKind, GOAL_Y, H, LANES, W};
use tutorial_frog::frog::rules::{Command, Rules};
use tutorial_frog::frog::{Crossing, Dir, End, Event, Phase, Pos};

/// 1ティックの実時間(10Hz)。実時間との対応は画面の側で決める(ルールはティックしか知らない)。
const TICK_SECONDS: f32 = 0.1;
/// 演出を出しておくティック数。
const FX_TICKS: u32 = 8;
const CELL: f32 = 48.0;
const TOP: f32 = 44.0;
const LEFT: f32 = 24.0;

const BANK: Color = Color::new(0.22, 0.32, 0.18, 1.0);
const ROAD: Color = Color::new(0.16, 0.16, 0.18, 1.0);
const WATER: Color = Color::new(0.13, 0.25, 0.45, 1.0);
const CAR: Color = Color::new(0.90, 0.55, 0.20, 1.0);
const LOG: Color = Color::new(0.50, 0.33, 0.18, 1.0);
const FROG: Color = Color::new(0.45, 0.85, 0.35, 1.0);
const NEST: Color = Color::new(0.10, 0.18, 0.10, 1.0);

/// 演出。出来事から作る(ルールの判断はしない)。
struct Fx {
    at: Pos,
    color: Color,
    left: u32,
}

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

/// マスの左上の画面座標(y は上が奥)。`x` は小数(列の動きの補間)。
fn screen(x: f32, y: u8) -> Vec2 {
    vec2(LEFT + x * CELL, TOP + f32::from(H - 1 - y) * CELL)
}

struct App {
    sim: ValueRuntime<Rules>,
    prev: Crossing,
    script: Vec<Cue>,
    next_script: usize,
    fx: Vec<Fx>,
    /// このティックにかえるが死んだか巣をうめた(跳びの補間をしない)
    warped: bool,
    paused: bool,
}

impl App {
    fn new(script: Vec<Cue>) -> Self {
        let sim = ValueRuntime::<Rules>::default();
        Self {
            prev: sim.state().clone(),
            sim,
            script,
            next_script: 0,
            fx: Vec::new(),
            warped: false,
            paused: false,
        }
    }

    fn command(&mut self, command: Command) {
        let events = self.sim.command(command);
        self.react(&events);
    }

    /// 1ティック進める。台本のコマンドは「そのティックに達してから」当てる。
    fn step(&mut self) {
        let before = self.sim.state().clone();
        self.warped = false;
        while let Some(cue) = self.script.get(self.next_script) {
            if cue.tick > self.sim.tick() {
                break;
            }
            tell_line(cue.line);
            if let Some(command) = cue.command.clone() {
                self.command(command);
            }
            self.next_script += 1;
        }
        let events = self.sim.step();
        self.react(&events);
        self.prev = before;
        for fx in &mut self.fx {
            fx.left = fx.left.saturating_sub(1);
        }
        self.fx.retain(|fx| fx.left > 0);
    }

    fn react(&mut self, events: &[Event]) {
        for event in events {
            match *event {
                Event::Died { at, .. } => {
                    self.warped = true;
                    self.fx.push(Fx {
                        at,
                        color: RED,
                        left: FX_TICKS,
                    });
                }
                Event::NestFilled { nest, .. } => {
                    self.warped = true;
                    let x = tutorial_frog::frog::data::NESTS[usize::from(nest)];
                    self.fx.push(Fx {
                        at: Pos { x, y: GOAL_Y },
                        color: YELLOW,
                        left: FX_TICKS,
                    });
                }
                _ => {}
            }
        }
    }

    fn handle_input(&mut self) {
        if is_key_pressed(KeyCode::Space) {
            self.paused = !self.paused;
        }
        if is_key_pressed(KeyCode::Enter) {
            self.command(Command::Start { seed: 1 });
        }
        let keys = [
            (KeyCode::Up, KeyCode::W, Dir::Up),
            (KeyCode::Down, KeyCode::S, Dir::Down),
            (KeyCode::Left, KeyCode::A, Dir::Left),
            (KeyCode::Right, KeyCode::D, Dir::Right),
        ];
        for (a, b, dir) in keys {
            if is_key_pressed(a) || is_key_pressed(b) {
                self.command(Command::Hop { dir });
            }
        }
    }

    fn draw(&self, alpha: f32) {
        clear_background(Color::new(0.05, 0.06, 0.06, 1.0));
        let s = self.sim.state();
        // 行の地面
        for y in 0..H {
            let color = match lane_at(y).map(|i| LANES[i].kind) {
                Some(LaneKind::Road) => ROAD,
                Some(LaneKind::River) => WATER,
                None => BANK,
            };
            let p = screen(0.0, y);
            draw_rectangle(p.x, p.y, f32::from(W) * CELL, CELL, color);
        }
        // 巣ととんぼ
        for x in 0..W {
            if let Some(n) = nest_at(x) {
                let p = screen(f32::from(x), GOAL_Y);
                draw_rectangle(p.x + 4.0, p.y + 4.0, CELL - 8.0, CELL - 8.0, NEST);
                if s.nests[n] {
                    draw_circle(p.x + CELL / 2.0, p.y + CELL / 2.0, CELL * 0.3, FROG);
                } else if s.dragonfly.is_some_and(|f| usize::from(f.nest) == n) {
                    draw_circle(p.x + CELL / 2.0, p.y + CELL / 2.0, CELL * 0.15, SKYBLUE);
                }
            }
        }
        // 車と丸太: このティックに動いた列は、前の位置から向きの分だけ補間する
        for (i, lane) in LANES.iter().enumerate() {
            let moved = s.offsets[i] != self.prev.offsets[i] && s.phase != Phase::Ready;
            let shift = if moved {
                f32::from(lane.dir) * (alpha - 1.0)
            } else {
                0.0
            };
            let color = match lane.kind {
                LaneKind::Road => CAR,
                LaneKind::River => LOG,
            };
            for x in 0..W {
                if !s.occupied(x, lane.y) {
                    continue;
                }
                // 盤の端で回り込むので、左右の写しも描いて後で外側を隠す
                for wrap in [-1.0, 0.0, 1.0] {
                    let fx = f32::from(x) + shift + wrap * f32::from(W);
                    let p = screen(fx, lane.y);
                    let inset = if lane.kind == LaneKind::Road {
                        8.0
                    } else {
                        6.0
                    };
                    draw_rectangle(p.x, p.y + inset, CELL, CELL - inset * 2.0, color);
                }
            }
        }
        // かえる(跳びを補間。死んだ・巣をうめたティックは補間しない)
        if s.phase != Phase::Ready {
            let now = vec2(f32::from(s.frog.x), f32::from(s.frog.y));
            let before = vec2(f32::from(self.prev.frog.x), f32::from(self.prev.frog.y));
            let at = if self.warped || before.distance(now) > 1.5 {
                now
            } else {
                before.lerp(now, alpha)
            };
            let p = vec2(LEFT + at.x * CELL, TOP + (f32::from(H - 1) - at.y) * CELL);
            draw_circle(p.x + CELL / 2.0, p.y + CELL / 2.0, CELL * 0.32, FROG);
        }
        // 演出
        for fx in &self.fx {
            let p = screen(f32::from(fx.at.x), fx.at.y);
            let t = 1.0 - fx.left as f32 / FX_TICKS as f32;
            let c = Color::new(fx.color.r, fx.color.g, fx.color.b, 1.0 - t);
            draw_circle_lines(p.x + CELL / 2.0, p.y + CELL / 2.0, CELL * (0.3 + t), 3.0, c);
        }
        // 盤の外を隠す(回り込みの写し)
        let bg = Color::new(0.05, 0.06, 0.06, 1.0);
        let board_h = f32::from(H) * CELL;
        draw_rectangle(0.0, TOP, LEFT, board_h, bg);
        let right = LEFT + f32::from(W) * CELL;
        draw_rectangle(right, TOP, screen_width() - right, board_h, bg);

        // HUD(既定フォントは英数字のみ)
        let phase = match s.phase {
            Phase::Ready => "  - press Enter",
            Phase::Playing => "",
            Phase::Finished(End::Clear) => "  - CLEAR",
            Phase::Finished(End::GameOver) => "  - GAME OVER",
        };
        let pause = if self.paused { "  [PAUSED]" } else { "" };
        let hud = format!(
            "score {:>4}  lives {}  time {:>3}  tick {:>4}{phase}{pause}",
            s.score,
            s.lives,
            s.time_left,
            self.sim.tick()
        );
        draw_text(&hud, LEFT, 28.0, 24.0, WHITE);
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
        window_title: "omochabox tutorial: frog".to_string(),
        window_width: (LEFT * 2.0 + f32::from(W) * CELL) as i32,
        window_height: (TOP + f32::from(H) * CELL + 24.0) as i32,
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
            // 画像保存モード: 実時間に関係なく1フレーム1ティック進め、指定ティックで保存して終了
            if app.sim.tick() < *tick {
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
