//! 小競り合いの画面(Macroquad)。ここはルールを書かない。やることは次の4つだけ:
//!   1. 固定ティック(30Hz)でランタイムを進める(画面のフレームレートとは独立)
//!   2. 見る人の見え方(`view`)を、前ティックとの位置の補間をつけて描く。霧の外は暗くする
//!   3. 出来事(攻撃・撃破・拠点への攻撃)から演出を作る。見る人に見えない出来事は演出しない
//!   4. 入力をコマンドに変えて `Runtime::command` に渡す。青は遊び手(`bot::Bot`)が動かす(画面の側の相手役)
//!
//! 使い方:
//!   cargo run -p game-rts-skirmish-view                                                   # 赤で遊ぶ(青は遊び手)
//!   cargo run -p game-rts-skirmish-view -- examples/game/rts/skirmish/scenarios/fog.scn   # 台本を再生
//!   cargo run -p game-rts-skirmish-view -- <台本> --shot 120 out.png                      # 120 ティック目を画像に保存
//!
//! 操作(遊ぶとき): 左ドラッグ = 赤のユニットを選ぶ(Shift で足す)/ 右クリック = 移動 /
//!   A を押しながら右クリック = 進撃 / S = 停止 / 1・2・3 = 歩兵・弓兵・騎兵を作る
//! 共通: V = 見る人(赤 → 青 → 観戦者 → 審判)/ Space = 一時停止 / R = 最初から

use std::collections::BTreeSet;
use std::str::FromStr;

use game_rts_skirmish::bot::{Bot, Strategy};
use game_rts_skirmish::skirmish::rules::{Command, Rules};
use game_rts_skirmish::skirmish::{
    view, Battlefield, Event, Kind, Order, Role, Team, Unit, UnitId, Verdict, View, BASE_HP,
    BASE_RADIUS, FIELD_H, FIELD_W,
};
use macroquad::prelude::*;
use omochabox::{Seen, Visibility};
use omochabox_runtime::scenario::{self, Action};
use omochabox_runtime::{Runtime, ValueRuntime};

/// 1ティックの実時間(30Hz)。実時間との対応は画面の側の仕事。
const TICK_SECONDS: f32 = 1.0 / 30.0;
/// 相手役(青)が考える間隔(ティック)。
const BOT_THINK: u32 = 5;
const ATTACK_FX_TICKS: u32 = 6;
const DEATH_FX_TICKS: u32 = 18;
const HIT_FX_TICKS: u32 = 8;
const UNIT_R: f32 = 7.0;
/// 霧を描くマスの大きさ(画面の点)。
const FOG_TILE: i32 = 16;
const HUD: f32 = 64.0;

const RED: Color = Color::new(0.92, 0.32, 0.28, 1.0);
const BLUE: Color = Color::new(0.32, 0.56, 0.96, 1.0);
const GROUND: Color = Color::new(0.13, 0.16, 0.13, 1.0);
const GRID: Color = Color::new(0.17, 0.21, 0.17, 1.0);
const FOG: Color = Color::new(0.06, 0.07, 0.06, 1.0);

/// 見る人の順(V で切り替える)。`None` は審判。
const VIEWERS: [Option<Role>; 4] = [
    Some(Role::Seat(Team::Red)),
    Some(Role::Seat(Team::Blue)),
    Some(Role::Spectator),
    None,
];

fn team_color(team: Team) -> Color {
    match team {
        Team::Red => RED,
        Team::Blue => BLUE,
    }
}

fn viewer_name(v: Option<Role>) -> String {
    v.map_or("referee".into(), |r| r.to_string())
}

/// 演出。出来事から作る(ルールの判断はしない)。
enum Fx {
    Attack { from: Vec2, to: Vec2, left: u32 },
    Death { at: Vec2, color: Color, left: u32 },
    Hit { team: Team, left: u32 },
}

impl Fx {
    fn tick(&mut self) -> bool {
        let left = match self {
            Fx::Attack { left, .. } | Fx::Death { left, .. } | Fx::Hit { left, .. } => left,
        };
        *left = left.saturating_sub(1);
        *left > 0
    }
}

/// 台本: 何ティック目に・どのコマンドを。`step until …` から後は、決着まで流すだけ。
struct Script {
    viewer: Option<Role>,
    cues: Vec<Cue>,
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
        Some(Role::from_str(&name).unwrap_or_else(|_| panic!("{path}: 役割 {name} はない")))
    });
    let mut cues = Vec::new();
    let mut tick = 0;
    for line in scenario::parse::<Rules>(source).unwrap_or_else(|e| panic!("{path}: {e}")) {
        if let Some(at) = line.at {
            tick = tick.max(at);
        }
        let (command, steps) = match line.action {
            Action::Command(c) => (Some(c), 0),
            Action::Step(n) => (None, n),
            Action::Show => (None, 0),
            _ => break,
        };
        cues.push(Cue {
            tick,
            line: line.number,
            command,
        });
        tick += steps;
    }
    Script {
        viewer: viewer.unwrap_or(None),
        cues,
    }
}

struct Options {
    script: Option<String>,
    shot: Option<(u64, String)>,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut opts = Options {
        script: None,
        shot: None,
    };
    while let Some(arg) = args.next() {
        if arg == "--shot" {
            let tick = args
                .next()
                .and_then(|t| t.parse().ok())
                .expect("--shot <ティック> <png>");
            opts.shot = Some((tick, args.next().expect("--shot <ティック> <png>")));
        } else {
            opts.script = Some(arg);
        }
    }
    opts
}

fn to_screen(x: i32, y: i32) -> Vec2 {
    vec2(x as f32, y as f32 + HUD)
}

fn unit_pos(u: &Unit) -> Vec2 {
    to_screen(u.pos.x, u.pos.y)
}

struct App {
    sim: ValueRuntime<Rules>,
    prev: Battlefield,
    /// 台本(なければ遊ぶ)
    script: Option<Vec<Cue>>,
    next: usize,
    bot: Bot,
    viewer: usize,
    fx: Vec<Fx>,
    selected: BTreeSet<UnitId>,
    drag: Option<Vec2>,
    paused: bool,
}

impl App {
    fn new(script: Option<&Script>) -> Self {
        let viewer = script.map_or(Some(Role::Seat(Team::Red)), |s| s.viewer);
        App {
            sim: ValueRuntime::default(),
            prev: Battlefield::default(),
            script: script.map(|s| s.cues.clone()),
            next: 0,
            bot: Bot::new(Team::Blue, Strategy::Counter),
            viewer: VIEWERS.iter().position(|v| *v == viewer).unwrap_or(0),
            fx: Vec::new(),
            selected: BTreeSet::new(),
            drag: None,
            paused: false,
        }
    }

    fn viewer(&self) -> Option<Role> {
        VIEWERS[self.viewer]
    }

    fn command(&mut self, command: Command) {
        let before = self.sim.state().clone();
        let events = self.sim.command(command);
        self.react(&events, &before);
    }

    /// 1ティック進める。台本のコマンドは、そのティックに達してから当てる。遊ぶときは青を遊び手が動かす。
    fn step(&mut self) {
        let tick = self.sim.tick();
        if let Some(script) = &self.script {
            let due: Vec<Cue> = script[self.next..]
                .iter()
                .take_while(|cue| cue.tick <= tick)
                .cloned()
                .collect();
            self.next += due.len();
            for cue in due {
                tell_line(cue.line);
                if let Some(c) = cue.command {
                    self.command(c);
                }
            }
        } else {
            let ready = tick.is_multiple_of(u64::from(BOT_THINK));
            let mut first = true;
            while let Some(c) = self.bot.decide(ready && first, self.sim.state()) {
                first = false;
                self.command(c);
            }
        }
        let before = self.sim.state().clone();
        let events = self.sim.step();
        self.react(&events, &before);
        self.prev = before;
        self.fx.retain_mut(Fx::tick);
        let alive: BTreeSet<UnitId> = self.sim.state().units().iter().map(|u| u.id).collect();
        self.selected.retain(|id| alive.contains(id));
    }

    /// 出来事から演出を作る。見る人に見えない出来事は演出しない。位置は出来事の前の状態から取る。
    fn react(&mut self, events: &[Event], before: &Battlefield) {
        let viewer = self.viewer();
        for e in events {
            if Rules::event_scope(e).seen_by(viewer.as_ref()) == Seen::Hidden {
                continue;
            }
            match *e {
                Event::Attacked {
                    attacker, target, ..
                } => {
                    if let (Some(a), Some(t)) = (before.unit(attacker), before.unit(target)) {
                        self.fx.push(Fx::Attack {
                            from: unit_pos(a),
                            to: unit_pos(t),
                            left: ATTACK_FX_TICKS,
                        });
                    }
                }
                Event::Died { unit, team, .. } => {
                    if let Some(u) = before.unit(unit) {
                        self.fx.push(Fx::Death {
                            at: unit_pos(u),
                            color: team_color(team),
                            left: DEATH_FX_TICKS,
                        });
                    }
                }
                Event::BaseHit { team, .. } => self.fx.push(Fx::Hit {
                    team,
                    left: HIT_FX_TICKS,
                }),
                _ => {}
            }
        }
    }

    fn handle_input(&mut self) {
        if is_key_pressed(KeyCode::Space) {
            self.paused = !self.paused;
        }
        if is_key_pressed(KeyCode::V) {
            self.viewer = (self.viewer + 1) % VIEWERS.len();
        }
        if self.script.is_some() {
            return;
        }
        let me = Team::Red;
        let mouse = Vec2::from(mouse_position());
        let world = |p: Vec2| (p.x.round() as i32, (p.y - HUD).round() as i32);
        if is_mouse_button_pressed(MouseButton::Left) {
            self.drag = Some(mouse);
        }
        if is_mouse_button_released(MouseButton::Left) {
            let start = self.drag.take().unwrap_or(mouse);
            let (lo, hi) = (start.min(mouse), start.max(mouse));
            if !is_key_down(KeyCode::LeftShift) {
                self.selected.clear();
            }
            let mine = self.sim.state().units().iter().filter(|u| u.team == me);
            if (hi - lo).length() < 4.0 {
                let hit = mine
                    .filter(|u| unit_pos(u).distance(mouse) <= UNIT_R * 2.0)
                    .min_by(|a, b| {
                        unit_pos(a)
                            .distance(mouse)
                            .total_cmp(&unit_pos(b).distance(mouse))
                    });
                self.selected.extend(hit.map(|u| u.id));
            } else {
                self.selected.extend(
                    mine.filter(|u| {
                        let p = unit_pos(u);
                        p.cmpge(lo).all() && p.cmple(hi).all()
                    })
                    .map(|u| u.id),
                );
            }
        }
        if is_mouse_button_pressed(MouseButton::Right) {
            let (x, y) = world(mouse);
            let attack = is_key_down(KeyCode::A);
            for unit in self.selected.clone() {
                self.command(if attack {
                    Command::Attack {
                        team: me,
                        unit,
                        x,
                        y,
                    }
                } else {
                    Command::Move {
                        team: me,
                        unit,
                        x,
                        y,
                    }
                });
            }
        }
        if is_key_pressed(KeyCode::S) {
            for unit in self.selected.clone() {
                self.command(Command::Stop { team: me, unit });
            }
        }
        for (key, kind) in [
            (KeyCode::Key1, Kind::Infantry),
            (KeyCode::Key2, Kind::Archer),
            (KeyCode::Key3, Kind::Cavalry),
        ] {
            if is_key_pressed(key) {
                self.command(Command::Train { team: me, kind });
            }
        }
    }

    fn interpolated(&self, u: &Unit, alpha: f32) -> Vec2 {
        let now = unit_pos(u);
        self.prev
            .unit(u.id)
            .map_or(now, |b| unit_pos(b).lerp(now, alpha))
    }

    fn draw(&self, alpha: f32) {
        clear_background(Color::new(0.05, 0.06, 0.06, 1.0));
        draw_rectangle(0.0, HUD, FIELD_W as f32, FIELD_H as f32, GROUND);
        let state = self.sim.state();
        let viewer = self.viewer();
        let v = view(state, viewer);
        // 霧: 見る人が陣営なら、その陣営に見えないマスを暗くする(ユニットより先に描く。
        // 霧の中の相手は見え方に入っていないので、上に描かれることはない)
        if let Some(Role::Seat(team)) = viewer {
            for ty in (0..FIELD_H).step_by(FOG_TILE as usize) {
                for tx in (0..FIELD_W).step_by(FOG_TILE as usize) {
                    let c = game_rts_skirmish::skirmish::Pos {
                        x: tx + FOG_TILE / 2,
                        y: ty + FOG_TILE / 2,
                    };
                    if !state.sees(team, c) {
                        let p = to_screen(tx, ty);
                        draw_rectangle(p.x, p.y, FOG_TILE as f32, FOG_TILE as f32, FOG);
                    }
                }
            }
        }

        for x in (0..=FIELD_W).step_by(80) {
            let (a, b) = (to_screen(x, 0), to_screen(x, FIELD_H));
            draw_line(a.x, a.y, b.x, b.y, 1.0, GRID);
        }
        for y in (0..=FIELD_H).step_by(80) {
            let (a, b) = (to_screen(0, y), to_screen(FIELD_W, y));
            draw_line(a.x, a.y, b.x, b.y, 1.0, GRID);
        }
        // 拠点(位置と体力は誰にでも見える)
        for team in Team::ALL {
            let p = to_screen(team.base_pos().x, team.base_pos().y);
            let hit = self
                .fx
                .iter()
                .any(|f| matches!(f, Fx::Hit { team: t, .. } if *t == team));
            let size = BASE_RADIUS as f32 * 2.0;
            let color = if hit { WHITE } else { team_color(team) };
            draw_rectangle(p.x - size / 2.0, p.y - size / 2.0, size, size, color);
            let ratio = v.bases[team.index()].hp.0 as f32 / BASE_HP.0 as f32;
            bar(p.x, p.y - size / 2.0 - 8.0, size, ratio);
        }

        // ユニット(見えるものだけ)
        for u in &v.units {
            let p = self.interpolated(u, alpha);
            if let Order::MoveTo(g) | Order::AttackMove(g) = u.order {
                if viewer.is_none() || viewer == Some(Role::Seat(u.team)) {
                    let g = to_screen(g.x, g.y);
                    let c = team_color(u.team);
                    draw_line(p.x, p.y, g.x, g.y, 1.0, Color::new(c.r, c.g, c.b, 0.25));
                }
            }
            shape(u.kind, p, team_color(u.team));
            if self.selected.contains(&u.id) {
                draw_circle_lines(p.x, p.y, UNIT_R + 4.0, 2.0, WHITE);
            }
            bar(
                p.x - UNIT_R,
                p.y - UNIT_R - 6.0,
                UNIT_R * 2.0,
                u.hp.0 as f32 / u.kind.def().hp.0 as f32,
            );
        }

        // 演出
        for fx in &self.fx {
            match *fx {
                Fx::Attack { from, to, left } => {
                    let t = left as f32 / ATTACK_FX_TICKS as f32;
                    draw_line(
                        from.x,
                        from.y,
                        to.x,
                        to.y,
                        2.0,
                        Color::new(1.0, 0.95, 0.6, t),
                    );
                }
                Fx::Death { at, color, left } => {
                    let t = 1.0 - left as f32 / DEATH_FX_TICKS as f32;
                    draw_circle_lines(
                        at.x,
                        at.y,
                        UNIT_R * (1.0 + t * 3.0),
                        2.0,
                        Color::new(color.r, color.g, color.b, 1.0 - t),
                    );
                }
                Fx::Hit { .. } => {}
            }
        }

        // 選択の枠
        if let Some(start) = self.drag {
            let m = Vec2::from(mouse_position());
            let (lo, hi) = (start.min(m), start.max(m));
            draw_rectangle_lines(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y, 1.0, WHITE);
        }
        self.hud(&v);
    }

    /// HUD(既定のフォントは英数字だけ)。
    fn hud(&self, v: &View) {
        let mut top = format!("tick {:>5}   view: {}", v.tick, viewer_name(self.viewer()));
        if let Some(verdict) = v.verdict {
            top.push_str(match verdict {
                Verdict::RedWin => "   RED WINS",
                Verdict::BlueWin => "   BLUE WINS",
                Verdict::Draw => "   DRAW",
            });
        }
        if self.paused {
            top.push_str("   [PAUSED]");
        }
        draw_text(&top, 12.0, 24.0, 24.0, WHITE);
        let mut line = String::new();
        for team in Team::ALL {
            let b = &v.bases[team.index()];
            line.push_str(&format!("{team} base {:>3}", b.hp.0));
            if let Some(money) = b.money {
                line.push_str(&format!(" gold {money:>4}"));
            }
            if let Some((queue, progress)) = &b.queue {
                let names: Vec<String> = queue.iter().map(|k| k.to_string()).collect();
                line.push_str(&format!(" [{}] {progress}", names.join(" ")));
            }
            line.push_str("     ");
        }
        draw_text(&line, 12.0, 50.0, 20.0, LIGHTGRAY);
        if self.script.is_none() {
            let help = "drag: select  right: move  A+right: attack  S: stop  1/2/3: train  V: view  R: restart";
            draw_text(help, 12.0, screen_height() - 10.0, 18.0, GRAY);
        }
    }
}

/// 種類ごとの形: 歩兵 = 四角・弓兵 = 三角・騎兵 = 丸。
fn shape(kind: Kind, p: Vec2, color: Color) {
    match kind {
        Kind::Infantry => draw_rectangle(
            p.x - UNIT_R,
            p.y - UNIT_R,
            UNIT_R * 2.0,
            UNIT_R * 2.0,
            color,
        ),
        Kind::Archer => draw_triangle(
            vec2(p.x, p.y - UNIT_R - 1.0),
            vec2(p.x - UNIT_R, p.y + UNIT_R),
            vec2(p.x + UNIT_R, p.y + UNIT_R),
            color,
        ),
        Kind::Cavalry => draw_circle(p.x, p.y, UNIT_R, color),
    }
}

fn bar(x: f32, y: f32, w: f32, ratio: f32) {
    draw_rectangle(x, y, w, 3.0, Color::new(0.0, 0.0, 0.0, 0.6));
    draw_rectangle(x, y, w * ratio, 3.0, Color::new(0.4, 0.9, 0.4, 1.0));
}

fn window_conf() -> Conf {
    Conf {
        window_title: "omochabox skirmish".to_string(),
        window_width: FIELD_W,
        window_height: FIELD_H + HUD as i32 + 24,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let opts = options();
    let script = read_script(opts.script.as_deref())
        .await
        .map(|(path, source)| load_script(&path, &source));
    let mut app = App::new(script.as_ref());
    let mut acc = 0.0f32;
    loop {
        if let Some((tick, path)) = &opts.shot {
            // 画像保存: 実時間に関係なく1フレーム1ティック進め、指定のティックで保存して終了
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
            app = App::new(script.as_ref());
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
