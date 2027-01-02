//! リバーシの画面(Macroquad)。ここはルールを書かない。やることは次の3つだけ:
//!   1. 状態を描く(盤・石・置ける升)。返る動きは出来事(`Event::Flipped`)から作る
//!   2. 入力をコマンドに変えて `Runtime::command` に渡す。置ける升はルールの `Reversi::legal_moves` に聞く
//!   3. 人の席でない側は対戦相手(`bot::ROSTER`)が少し間をおいて指す(画面の側の相手役)
//!
//! 使い方:
//!   cargo run -p game-boardgame-reversi-view                                                         # 自分で遊ぶ
//!   cargo run -p game-boardgame-reversi-view -- examples/game/boardgame/reversi/scenarios/match.scn  # 台本を再生
//!   cargo run -p game-boardgame-reversi-view -- [<台本>] --shot 20 out.png                           # 20 手目を画像に保存
//!
//! 操作: 点のある升をクリック = 置く / S = 人の席(黒 → 白 → 2人とも → 遊び手どうし)/ B = 対戦相手 /
//!   G = 投了 / Space = 一時停止 / R = 最初から(右の欄のボタンでも同じ)

use game_boardgame_reversi::bot::{Style, ROSTER};
use game_boardgame_reversi::reversi::rules::{Command, Rules};
use game_boardgame_reversi::reversi::{Board, Event, Reason, Reversi, Side, Square};
use macroquad::prelude::*;
use omochabox::Rng;
use omochabox_bot::{ask, Npc};
use omochabox_runtime::scenario::{self, Action};
use omochabox_runtime::{Runtime, ValueRuntime};

/// 始めの対戦相手(`ROSTER` の番号)。
const BOT: usize = 1;
/// 対戦相手が指すまで(秒)。
const BOT_SECONDS: f32 = 0.7;
/// 台本の1手の間隔(秒)。
const SCRIPT_SECONDS: f32 = 0.5;
/// 石が返り終わるまで(秒)。
const FLIP_SECONDS: f32 = 0.35;
const WIDTH: f32 = 760.0;
const HEIGHT: f32 = 540.0;
const CELL: f32 = 60.0;
const BOARD_X: f32 = 36.0;
const BOARD_Y: f32 = 40.0;
const PANEL_X: f32 = 546.0;
const PANEL_W: f32 = 190.0;
const LOG_LINES: usize = 9;

const BG: Color = Color::new(0.08, 0.10, 0.12, 1.0);
const FELT: Color = Color::new(0.10, 0.44, 0.29, 1.0);
const GRID: Color = Color::new(0.04, 0.24, 0.16, 1.0);
const BUTTON: Color = Color::new(0.20, 0.24, 0.30, 1.0);
const HOVER: Color = Color::new(0.30, 0.36, 0.45, 1.0);
const ACCENT: Color = Color::new(0.97, 0.80, 0.32, 1.0);

fn stone_color(side: Side) -> Color {
    match side {
        Side::Black => Color::new(0.07, 0.08, 0.09, 1.0),
        Side::White => Color::new(0.94, 0.94, 0.90, 1.0),
    }
}

/// 升の左上。
fn corner(index: usize) -> Vec2 {
    vec2(
        BOARD_X + (index % 8) as f32 * CELL,
        BOARD_Y + (index / 8) as f32 * CELL,
    )
}

/// 画面の点にある升。
fn square_at(p: Vec2) -> Option<Square> {
    let hit = |i: usize| {
        let c = corner(i);
        Rect::new(c.x, c.y, CELL, CELL).contains(p)
    };
    Board::squares()
        .enumerate()
        .find(|(i, _)| hit(*i))
        .map(|(_, at)| at)
}

/// 人の席。残りは遊び手が指す。
#[derive(Clone, Copy, PartialEq)]
enum People {
    Only(Side),
    Both,
    Nobody,
}

impl People {
    fn plays(self, side: Side) -> bool {
        match self {
            People::Only(s) => s == side,
            People::Both => true,
            People::Nobody => false,
        }
    }

    fn next(self) -> People {
        match self {
            People::Only(Side::Black) => People::Only(Side::White),
            People::Only(Side::White) => People::Both,
            People::Both => People::Nobody,
            People::Nobody => People::Only(Side::Black),
        }
    }

    fn label(self) -> String {
        match self {
            People::Only(s) => format!("you: {s}"),
            People::Both => "you: both sides".into(),
            People::Nobody => "you: watch".into(),
        }
    }
}

/// ボタンとキーですること。
#[derive(Clone, Copy)]
enum Press {
    People,
    Bot,
    Resign,
    Restart,
}

struct Options {
    script: Option<String>,
    shot: Option<(usize, String)>,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut opts = Options {
        script: None,
        shot: None,
    };
    while let Some(arg) = args.next() {
        if arg == "--shot" {
            let n = args
                .next()
                .and_then(|t| t.parse().ok())
                .expect("--shot <手> <png>");
            opts.shot = Some((n, args.next().expect("--shot <手> <png>")));
        } else {
            opts.script = Some(arg);
        }
    }
    opts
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

/// 台本のコマンドと行番号(ステップはこのゲームでは何も起こさないので飛ばす)。
fn load_script(path: &str, source: &str) -> Vec<(usize, Command)> {
    scenario::parse::<Rules>(source)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .into_iter()
        .filter_map(|line| match line.action {
            Action::Command(c) => Some((line.number, c)),
            _ => None,
        })
        .collect()
}

/// 出来事を1行の英語にする(既定のフォントは英数字だけ)。
fn describe(e: &Event) -> Option<String> {
    Some(match e {
        Event::Placed { side, at } => format!("{side} {at}"),
        Event::Passed { side } => format!("{side} has no move: pass"),
        Event::SetUp { turn } => format!("set up, {turn} to move"),
        Event::Ignored { reason } => format!("(ignored: {reason})"),
        Event::Flipped { .. } | Event::Finished { .. } => return None,
    })
}

struct App {
    sim: ValueRuntime<Rules>,
    /// 台本(自分で遊ぶときは `None`)と、次の手
    script: Option<Vec<(usize, Command)>>,
    next: usize,
    people: People,
    /// 対戦相手(`ROSTER` の番号)
    bot: usize,
    rng: Rng,
    timer: f32,
    paused: bool,
    played: usize,
    log: Vec<String>,
    last: Option<Square>,
    /// 返っている途中の石と、返り始めてからの時間
    flipping: Vec<Square>,
    flip_time: f32,
}

impl App {
    fn new(script: Option<Vec<(usize, Command)>>, people: People, seed: u64) -> Self {
        App {
            sim: ValueRuntime::from_state(Reversi::default()),
            script,
            next: 0,
            people,
            bot: BOT,
            rng: Rng::new(seed),
            timer: 0.0,
            paused: false,
            played: 0,
            log: Vec::new(),
            last: None,
            flipping: Vec::new(),
            flip_time: 0.0,
        }
    }

    /// 席と相手はそのままで、始めの局面に戻す。
    fn restart(&mut self) {
        self.sim = ValueRuntime::from_state(Reversi::default());
        self.next = 0;
        self.timer = 0.0;
        self.played = 0;
        self.log.clear();
        self.last = None;
        self.flipping.clear();
    }

    fn command(&mut self, command: Command) {
        self.played += 1;
        self.timer = 0.0;
        for e in self.sim.command(command) {
            self.log.extend(describe(&e));
            match e {
                Event::Placed { at, .. } => self.last = Some(at),
                Event::Flipped { squares, .. } => {
                    self.flipping = squares;
                    self.flip_time = 0.0;
                }
                Event::SetUp { .. } => {
                    self.last = None;
                    self.flipping.clear();
                }
                Event::Passed { .. } | Event::Finished { .. } | Event::Ignored { .. } => {}
            }
        }
    }

    /// 人が今置けるか。
    fn my_turn(&self) -> bool {
        let game = self.sim.state();
        self.script.is_none() && game.end.is_none() && self.people.plays(game.turn)
    }

    /// 1手進める(台本の次の手か、遊び手の手)。進めたら真。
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
        let game = self.sim.state();
        if self.people.plays(game.turn) {
            return false;
        }
        let mut npc: Npc<Style> = ROSTER[self.bot];
        let Some(command) = ask::<Rules>(&mut npc, &mut self.rng, game, &game.turn) else {
            return false;
        };
        self.command(command);
        true
    }

    fn buttons(&self) -> Vec<(Rect, String, Press)> {
        let mut list = Vec::new();
        if self.script.is_none() {
            list.push((format!("{} (S)", self.people.label()), Press::People));
            list.push((format!("bot: {} (B)", ROSTER[self.bot].name), Press::Bot));
            if self.my_turn() {
                list.push(("resign (G)".into(), Press::Resign));
            }
        }
        list.push(("restart (R)".into(), Press::Restart));
        // 下から積む
        let top = BOARD_Y + 8.0 * CELL - list.len() as f32 * 36.0 + 6.0;
        list.into_iter()
            .enumerate()
            .map(|(i, (label, press))| {
                let y = top + i as f32 * 36.0;
                (Rect::new(PANEL_X, y, PANEL_W, 30.0), label, press)
            })
            .collect()
    }

    fn press(&mut self, press: Press) {
        match press {
            Press::People if self.script.is_none() => self.people = self.people.next(),
            Press::Bot if self.script.is_none() => self.bot = (self.bot + 1) % ROSTER.len(),
            Press::Resign if self.my_turn() => self.command(Command::Resign),
            Press::Restart => self.restart(),
            Press::People | Press::Bot | Press::Resign => {}
        }
    }

    fn update(&mut self, dt: f32) {
        self.flip_time += dt;
        for (key, press) in [
            (KeyCode::S, Press::People),
            (KeyCode::B, Press::Bot),
            (KeyCode::G, Press::Resign),
            (KeyCode::R, Press::Restart),
        ] {
            if is_key_pressed(key) {
                self.press(press);
            }
        }
        if is_key_pressed(KeyCode::Space) {
            self.paused = !self.paused;
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            let m = Vec2::from(mouse_position());
            let hit = self.buttons().into_iter().find(|b| b.0.contains(m));
            if let Some((_, _, press)) = hit {
                self.press(press);
            } else if let Some(at) = square_at(m).filter(|_| self.my_turn()) {
                self.command(Command::Place { at });
            }
        }
        if self.paused {
            return;
        }
        self.timer += dt;
        let wait = if self.script.is_some() {
            SCRIPT_SECONDS
        } else {
            BOT_SECONDS
        };
        if self.timer >= wait {
            self.timer = 0.0;
            self.advance();
        }
    }

    fn draw(&self) {
        clear_background(BG);
        self.draw_board();
        self.draw_panel();
    }

    fn draw_board(&self) {
        let game = self.sim.state();
        let size = 8.0 * CELL;
        draw_rectangle(BOARD_X - 4.0, BOARD_Y - 4.0, size + 8.0, size + 8.0, GRID);
        draw_rectangle(BOARD_X, BOARD_Y, size, size, FELT);
        for i in 0..=8 {
            let d = i as f32 * CELL;
            draw_line(BOARD_X + d, BOARD_Y, BOARD_X + d, BOARD_Y + size, 2.0, GRID);
            draw_line(BOARD_X, BOARD_Y + d, BOARD_X + size, BOARD_Y + d, 2.0, GRID);
        }
        for i in 0..8 {
            let d = (i as f32 + 0.5) * CELL;
            let file = (b'a' + i) as char;
            centered(&file.to_string(), vec2(BOARD_X + d, 24.0), 20.0, GRAY);
            let rank = (i + 1).to_string();
            centered(&rank, vec2(18.0, BOARD_Y + d), 20.0, GRAY);
        }
        let moves = game.legal_moves();
        let mouse = square_at(Vec2::from(mouse_position()));
        for (i, at) in Board::squares().enumerate() {
            let c = corner(i) + CELL / 2.0;
            if let Some(side) = game.board.at(at) {
                self.draw_stone(at, side, c);
            } else if moves.contains(&at) {
                let ink = stone_color(game.turn);
                if self.my_turn() && mouse == Some(at) {
                    draw_circle(c.x, c.y, 25.0, Color { a: 0.5, ..ink });
                } else {
                    draw_circle(c.x, c.y, 7.0, Color { a: 0.45, ..ink });
                }
            }
            if self.last == Some(at) {
                draw_circle(c.x, c.y, 5.0, ACCENT);
            }
        }
    }

    /// 石。返っている途中は、前の色から今の色へ横幅を縮めて伸ばす。
    fn draw_stone(&self, at: Square, side: Side, c: Vec2) {
        let t = (self.flip_time / FLIP_SECONDS).min(1.0);
        let (color, width) = if self.flipping.contains(&at) && t < 1.0 {
            let shown = if t < 0.5 { side.other() } else { side };
            (shown, (t * std::f32::consts::PI).cos().abs())
        } else {
            (side, 1.0)
        };
        let shade = Color::new(0.0, 0.0, 0.0, 0.35);
        draw_ellipse(c.x + 1.5, c.y + 2.5, 25.0 * width, 25.0, 0.0, shade);
        draw_ellipse(c.x, c.y, 25.0 * width, 25.0, 0.0, stone_color(color));
    }

    fn draw_panel(&self) {
        let game = self.sim.state();
        for (i, side) in [Side::Black, Side::White].into_iter().enumerate() {
            let y = BOARD_Y + 18.0 + i as f32 * 44.0;
            if game.end.is_none() && game.turn == side {
                draw_rectangle(PANEL_X - 6.0, y - 20.0, PANEL_W + 12.0, 40.0, BUTTON);
            }
            draw_circle(PANEL_X + 16.0, y, 14.0, GRAY);
            draw_circle(PANEL_X + 16.0, y, 13.0, stone_color(side));
            let count = game.board.count(side).to_string();
            draw_text(&count, PANEL_X + 42.0, y + 11.0, 36.0, WHITE);
            let who = match () {
                _ if self.script.is_some() => "",
                _ if self.people.plays(side) => "you",
                _ => "bot",
            };
            draw_text(who, PANEL_X + 100.0, y + 7.0, 22.0, LIGHTGRAY);
        }
        let (text, color) = match game.end {
            Some(end) => {
                let result = match (end.winner, end.reason) {
                    (Some(s), Reason::NoMoves) => format!("{s} wins"),
                    (Some(s), Reason::Resign) => format!("{s} wins (resign)"),
                    (None, _) => "draw".into(),
                };
                (result, ACCENT)
            }
            None if self.paused => ("paused (Space)".into(), ACCENT),
            None => (format!("{} to move", game.turn), WHITE),
        };
        draw_text(&text, PANEL_X, BOARD_Y + 112.0, 24.0, color);
        let start = self.log.len().saturating_sub(LOG_LINES);
        for (i, line) in self.log[start..].iter().enumerate() {
            let y = BOARD_Y + 144.0 + i as f32 * 20.0;
            let color = if line.ends_with("pass") {
                ACCENT
            } else {
                LIGHTGRAY
            };
            draw_text(line, PANEL_X, y, 18.0, color);
        }
        let mouse = Vec2::from(mouse_position());
        for (rect, label, _) in self.buttons() {
            let color = if rect.contains(mouse) { HOVER } else { BUTTON };
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, color);
            draw_text(&label, rect.x + 10.0, rect.y + 20.0, 20.0, WHITE);
        }
    }
}

/// 点を中心に文字を置く。
fn centered(text: &str, at: Vec2, size: f32, color: Color) {
    let m = measure_text(text, None, size as u16, 1.0);
    draw_text(text, at.x - m.width / 2.0, at.y + size * 0.3, size, color);
}

fn window_conf() -> Conf {
    Conf {
        window_title: "omochabox reversi".to_string(),
        window_width: WIDTH as i32,
        window_height: HEIGHT as i32,
        sample_count: 4,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let opts = options();
    let script = read_script(opts.script.as_deref())
        .await
        .map(|(path, source)| load_script(&path, &source));
    if let Some((n, path)) = &opts.shot {
        // 画像保存: 指定の手まで進め(台本がなければ遊び手どうし)、保存して終了
        let mut app = App::new(script, People::Nobody, 1);
        while app.played < *n && app.advance() {}
        app.flip_time = FLIP_SECONDS;
        // 最初のフレームは文字の画像がまだそろわないので、3フレーム目を保存する
        for _ in 0..2 {
            app.draw();
            next_frame().await;
        }
        app.draw();
        get_screen_data().export_png(path);
        return;
    }
    // 遊び手の選ぶ手が毎回変わるように、始めた時刻を種にする(ルールの結果には効かない)
    let seed = macroquad::miniquad::date::now() as u64;
    let mut app = App::new(script, People::Only(Side::Black), seed);
    loop {
        app.update(get_frame_time().min(0.25));
        app.draw();
        next_frame().await;
    }
}
