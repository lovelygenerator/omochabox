//! 五目並べの画面(Macroquad)。ここはルールを書かない。やることは次の3つだけ:
//!   1. 状態を描く(盤・石・禁じ手の交点)。勝った並びは出来事(`Event::Lined`)から描く
//!   2. 入力をコマンドに変えて `Runtime::command` に渡す。禁じ手の交点はルールの `Gomoku::fouls` に聞く
//!   3. 人の席でない側は遊び手(`bot::best`)が少し間をおいて指す(画面の側の相手役)
//!
//! 使い方:
//!   cargo run -p game-boardgame-gomoku-view                                                        # 自分で遊ぶ
//!   cargo run -p game-boardgame-gomoku-view -- examples/game/boardgame/gomoku/scenarios/match.scn  # 台本を再生
//!   cargo run -p game-boardgame-gomoku-view -- [<台本>] --shot 20 out.png                          # 20 手目を画像に保存
//!
//! 操作: 交点をクリック = 置く / F = 黒の禁じ手の有無(最初から)/ S = 人の席(黒 → 白 → 2人とも → 遊び手どうし)/
//!   B = 遊び手の強さ / G = 投了 / Space = 一時停止 / R = 最初から(右の欄のボタンでも同じ)

use game_boardgame_gomoku::bot::{best, Strategy};
use game_boardgame_gomoku::gomoku::rules::{Command, Rules};
use game_boardgame_gomoku::gomoku::{Board, Event, Gomoku, Point, Reason, Rule, Side, SIZE};
use macroquad::prelude::*;
use omochabox::{Arg, Rng};
use omochabox_runtime::scenario::{self, Action};
use omochabox_runtime::{Runtime, ValueRuntime};

/// 遊び手が指すまで(秒)。
const BOT_SECONDS: f32 = 0.7;
/// 台本の1手の間隔(秒)。
const SCRIPT_SECONDS: f32 = 0.5;
const WIDTH: f32 = 760.0;
const HEIGHT: f32 = 540.0;
const CELL: f32 = 32.0;
const BOARD_X: f32 = 36.0;
const BOARD_Y: f32 = 40.0;
const PANEL_X: f32 = 546.0;
const PANEL_W: f32 = 190.0;
const LOG_LINES: usize = 8;

const BG: Color = Color::new(0.08, 0.10, 0.12, 1.0);
const WOOD: Color = Color::new(0.84, 0.66, 0.40, 1.0);
const GRID: Color = Color::new(0.33, 0.22, 0.10, 1.0);
const BUTTON: Color = Color::new(0.20, 0.24, 0.30, 1.0);
const HOVER: Color = Color::new(0.30, 0.36, 0.45, 1.0);
const ACCENT: Color = Color::new(0.97, 0.80, 0.32, 1.0);
const RED: Color = Color::new(0.84, 0.16, 0.14, 1.0);

fn stone_color(side: Side) -> Color {
    match side {
        Side::Black => Color::new(0.07, 0.08, 0.09, 1.0),
        Side::White => Color::new(0.94, 0.94, 0.90, 1.0),
    }
}

/// 交点の画面の位置。`index` は読む順の番号。
fn center(index: usize) -> Vec2 {
    vec2(
        BOARD_X + ((index % SIZE) as f32 + 0.5) * CELL,
        BOARD_Y + ((index / SIZE) as f32 + 0.5) * CELL,
    )
}

/// 画面の点に最も近い交点。
fn point_at(p: Vec2) -> Option<Point> {
    Board::points()
        .enumerate()
        .find(|(i, _)| {
            let d = (p - center(*i)).abs();
            d.x < CELL / 2.0 && d.y < CELL / 2.0
        })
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
    Rule,
    People,
    Strength,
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

fn fouls_label(rule: Rule) -> &'static str {
    match rule {
        Rule::Free => "off",
        Rule::Renju => "on",
    }
}

/// 出来事を1行の英語にする(既定のフォントは英数字だけ)。
fn describe(e: &Event) -> Option<String> {
    Some(match e {
        Event::Placed { side, at } => format!("{side} {at}"),
        Event::Started { rule } => format!("black's fouls: {}", fouls_label(*rule)),
        Event::SetUp { turn, .. } => format!("set up, {turn} to move"),
        Event::Ignored { reason } => format!("(ignored: {reason})"),
        Event::Lined { .. } | Event::Finished { .. } => return None,
    })
}

struct App {
    sim: ValueRuntime<Rules>,
    /// 台本(自分で遊ぶときは `None`)と、次の手
    script: Option<Vec<(usize, Command)>>,
    next: usize,
    people: People,
    strategy: Strategy,
    rng: Rng,
    timer: f32,
    paused: bool,
    played: usize,
    log: Vec<String>,
    last: Option<Point>,
    /// 勝った並び
    line: Vec<Point>,
    /// 手番の側の禁じ手の交点(数えるのに時間がかかるので、操作のたびに1回だけルールに聞く)
    fouls: Vec<Point>,
}

impl App {
    fn new(script: Option<Vec<(usize, Command)>>, people: People, seed: u64) -> Self {
        App {
            sim: ValueRuntime::from_state(Gomoku::default()),
            script,
            next: 0,
            people,
            strategy: Strategy::Guard,
            rng: Rng::new(seed),
            timer: 0.0,
            paused: false,
            played: 0,
            log: Vec::new(),
            last: None,
            line: Vec::new(),
            fouls: Vec::new(),
        }
    }

    /// 席と強さはそのままで、`rule` の始めの局面に戻す。
    fn restart(&mut self, rule: Rule) {
        self.sim = ValueRuntime::from_state(Gomoku::default());
        self.next = 0;
        self.timer = 0.0;
        self.played = 0;
        self.log.clear();
        self.last = None;
        self.line.clear();
        self.fouls.clear();
        // 台本は、設定も台本のコマンドで決める
        if self.script.is_none() && rule != Rule::Free {
            self.command(Command::Start { rule });
        }
    }

    fn command(&mut self, command: Command) {
        self.played += 1;
        self.timer = 0.0;
        for e in self.sim.command(command) {
            self.log.extend(describe(&e));
            match e {
                Event::Placed { at, .. } => self.last = Some(at),
                Event::Lined { points, .. } => self.line = points,
                Event::SetUp { .. } => {
                    self.last = None;
                    self.line.clear();
                }
                Event::Started { .. } | Event::Finished { .. } | Event::Ignored { .. } => {}
            }
        }
        self.fouls = self.sim.state().fouls();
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
        let moves = best(game, self.strategy);
        if moves.is_empty() {
            return false;
        }
        let at = self.rng.pick(&moves);
        self.command(Command::Place { at });
        true
    }

    fn buttons(&self) -> Vec<(Rect, String, Press)> {
        let mut list = Vec::new();
        if self.script.is_none() {
            let fouls = fouls_label(self.sim.state().rule);
            list.push((format!("fouls: {fouls} (F)"), Press::Rule));
            list.push((format!("{} (S)", self.people.label()), Press::People));
            list.push((format!("bot: {} (B)", self.strategy), Press::Strength));
            if self.my_turn() {
                list.push(("resign (G)".into(), Press::Resign));
            }
        }
        list.push(("restart (R)".into(), Press::Restart));
        // 下から積む
        let top = BOARD_Y + SIZE as f32 * CELL - list.len() as f32 * 36.0 + 6.0;
        list.into_iter()
            .enumerate()
            .map(|(i, (label, press))| {
                let y = top + i as f32 * 36.0;
                (Rect::new(PANEL_X, y, PANEL_W, 30.0), label, press)
            })
            .collect()
    }

    fn press(&mut self, press: Press) {
        let rule = self.sim.state().rule;
        match press {
            Press::Rule if self.script.is_none() => self.restart(match rule {
                Rule::Free => Rule::Renju,
                Rule::Renju => Rule::Free,
            }),
            Press::People if self.script.is_none() => self.people = self.people.next(),
            Press::Strength if self.script.is_none() => {
                let all = Strategy::ALL;
                let i = all.iter().position(|s| *s == self.strategy).unwrap_or(0);
                self.strategy = all[(i + 1) % all.len()];
            }
            Press::Resign if self.my_turn() => self.command(Command::Resign),
            Press::Restart => self.restart(rule),
            Press::Rule | Press::People | Press::Strength | Press::Resign => {}
        }
    }

    fn update(&mut self, dt: f32) {
        for (key, press) in [
            (KeyCode::F, Press::Rule),
            (KeyCode::S, Press::People),
            (KeyCode::B, Press::Strength),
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
            } else if let Some(at) = point_at(m).filter(|_| self.my_turn()) {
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
        let size = SIZE as f32 * CELL;
        draw_rectangle(BOARD_X, BOARD_Y, size, size, WOOD);
        let (first, last) = (center(0), center(SIZE * SIZE - 1));
        for i in 0..SIZE {
            let c = center(i * (SIZE + 1));
            draw_line(c.x, first.y, c.x, last.y, 1.5, GRID);
            draw_line(first.x, c.y, last.x, c.y, 1.5, GRID);
            let file = (b'a' + i as u8) as char;
            centered(&file.to_string(), vec2(c.x, 26.0), 18.0, GRAY);
            centered(&(SIZE - i).to_string(), vec2(20.0, c.y), 18.0, GRAY);
        }
        // 星(4線と中央)
        for (x, y) in [(3, 3), (11, 3), (7, 7), (3, 11), (11, 11)] {
            let c = center(y * SIZE + x);
            draw_circle(c.x, c.y, 3.5, GRID);
        }
        let mouse = point_at(Vec2::from(mouse_position())).filter(|_| self.my_turn());
        for (i, at) in Board::points().enumerate() {
            let c = center(i);
            if let Some(side) = game.board.at(at) {
                draw_circle(c.x + 1.0, c.y + 1.5, 14.0, Color::new(0.0, 0.0, 0.0, 0.35));
                draw_circle(c.x, c.y, 14.0, stone_color(side));
            } else if self.fouls.contains(&at) {
                let d = 5.0;
                draw_line(c.x - d, c.y - d, c.x + d, c.y + d, 3.0, RED);
                draw_line(c.x - d, c.y + d, c.x + d, c.y - d, 3.0, RED);
            } else if mouse == Some(at) {
                let ink = stone_color(game.turn);
                draw_circle(c.x, c.y, 14.0, Color { a: 0.5, ..ink });
            }
            if self.line.contains(&at) {
                draw_circle_lines(c.x, c.y, 14.0, 3.0, RED);
            }
            if self.last == Some(at) {
                draw_circle(c.x, c.y, 4.0, RED);
            }
        }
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
            draw_text(side.to_string(), PANEL_X + 42.0, y + 7.0, 24.0, WHITE);
            let who = match () {
                _ if self.script.is_some() => "",
                _ if self.people.plays(side) => "you",
                _ => "bot",
            };
            draw_text(who, PANEL_X + 110.0, y + 7.0, 22.0, LIGHTGRAY);
        }
        let (text, color) = match game.end {
            Some(end) => {
                let result = match (end.winner, end.reason) {
                    (Some(s), Reason::Resign) => format!("{s} wins (resign)"),
                    (Some(s), _) => format!("{s} wins"),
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
            draw_text(line, PANEL_X, y, 18.0, LIGHTGRAY);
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
        window_title: "omochabox gomoku".to_string(),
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
