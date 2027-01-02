//! チェスの画面(Macroquad)。ここはルールを書かない。やることは次の3つだけ:
//!   1. 状態を描く(盤・駒・王手・最後の手・棋譜・取られた駒)
//!   2. 入力をコマンドに変えて `Runtime::command` に渡す。動ける升はルールの `Chess::legal_moves` に聞く
//!   3. 人の席でない側は対戦相手(`bot::ROSTER`)が少し間をおいて指す(画面の側の相手役。引き分けの提案には応じない)
//!
//! 使い方:
//!   cargo run -p game-boardgame-chess-view                                                       # 自分で遊ぶ
//!   cargo run -p game-boardgame-chess-view -- examples/game/boardgame/chess/scenarios/opera.scn  # 台本を再生
//!   cargo run -p game-boardgame-chess-view -- [<台本>] --shot 20 out.png                         # 20 手目を画像に保存
//!
//! 操作: 駒をクリック → 動く先をクリック(昇格は出てくる4つの駒から選ぶ)/
//!   S = 人の席(白 → 黒 → 2人とも → 遊び手どうし)/ B = 対戦相手 / D = 引き分け(請求できるとき・2人で遊ぶとき)/
//!   G = 投了 / Space = 一時停止 / R = 最初から(右の欄のボタンでも同じ)

mod men;

use game_boardgame_chess::bot::{Style, ROSTER};
use game_boardgame_chess::chess::rules::{Command, Rules};
use game_boardgame_chess::chess::{
    Chess, End, Event, Man, Move, Piece, Position, Reason, Side, Square,
};
use macroquad::prelude::*;
use omochabox::Rng;
use omochabox_bot::{ask, Npc};
use omochabox_runtime::scenario::{self, Action};
use omochabox_runtime::{Runtime, ValueRuntime};

/// 始めの対戦相手(`ROSTER` の番号)。
const BOT: usize = 1;
/// 対戦相手が指すまで(秒)。
const BOT_SECONDS: f32 = 0.5;
/// 台本の1手の間隔(秒)。
const SCRIPT_SECONDS: f32 = 0.6;
const WIDTH: f32 = 800.0;
const HEIGHT: f32 = 576.0;
const CELL: f32 = 64.0;
const BOARD_X: f32 = 34.0;
const BOARD_Y: f32 = 20.0;
const PANEL_X: f32 = 566.0;
const PANEL_W: f32 = 214.0;
/// 棋譜に出す行の数。
const LOG_LINES: usize = 8;

const BG: Color = Color::new(0.08, 0.10, 0.12, 1.0);
const LIGHT: Color = Color::new(0.80, 0.74, 0.62, 1.0);
const DARK: Color = Color::new(0.47, 0.38, 0.31, 1.0);
const BUTTON: Color = Color::new(0.20, 0.24, 0.30, 1.0);
const HOVER: Color = Color::new(0.30, 0.36, 0.45, 1.0);
const ACCENT: Color = Color::new(0.97, 0.80, 0.32, 1.0);
const DANGER: Color = Color::new(0.90, 0.20, 0.15, 0.65);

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
            People::Only(Side::White) => People::Only(Side::Black),
            People::Only(Side::Black) => People::Both,
            People::Both => People::Nobody,
            People::Nobody => People::Only(Side::White),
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
    Draw(Draw),
    Resign,
    Restart,
}

/// 引き分けの、今できること。
#[derive(Clone, Copy)]
enum Draw {
    Claim,
    Accept,
    Offer,
}

impl Draw {
    fn command(self) -> Command {
        match self {
            Draw::Claim => Command::ClaimDraw,
            Draw::Accept => Command::AcceptDraw,
            Draw::Offer => Command::OfferDraw,
        }
    }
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

/// 決着の文(既定のフォントは英数字だけ)。
fn result(end: End) -> (String, &'static str) {
    let text = match end.winner {
        Some(side) => format!("{side} wins"),
        None => "draw".into(),
    };
    let reason = match end.reason {
        Reason::Checkmate => "checkmate",
        Reason::Resign => "resignation",
        Reason::Stalemate => "stalemate",
        Reason::DeadPosition => "not enough pieces",
        Reason::Threefold => "position repeated 3 times",
        Reason::Fivefold => "position repeated 5 times",
        Reason::FiftyMoves => "50 quiet moves",
        Reason::SeventyFiveMoves => "75 quiet moves",
        Reason::Agreement => "agreement",
    };
    (text, reason)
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
    /// 選んでいる駒
    selected: Option<Square>,
    /// 昇格の駒を選ぶ待ち(元の升・先の升)
    promoting: Option<(Square, Square)>,
    last: Option<Move>,
    /// 棋譜: 何手目か・白の手・黒の手
    sheet: Vec<(u16, String, String)>,
    /// 取られた駒
    taken: Vec<Man>,
    /// 引き分けの提案・受け付けなかった理由
    notice: String,
}

impl App {
    fn new(script: Option<Vec<(usize, Command)>>, people: People, seed: u64) -> Self {
        App {
            sim: ValueRuntime::from_state(Chess::default()),
            script,
            next: 0,
            people,
            bot: BOT,
            rng: Rng::new(seed),
            timer: 0.0,
            paused: false,
            played: 0,
            selected: None,
            promoting: None,
            last: None,
            sheet: Vec::new(),
            taken: Vec::new(),
            notice: String::new(),
        }
    }

    /// 席と相手はそのままで、始めの局面に戻す。
    fn restart(&mut self) {
        self.sim = ValueRuntime::from_state(Chess::default());
        self.next = 0;
        self.played = 0;
        self.timer = 0.0;
        self.clear();
    }

    /// 局面に付いた表示を消す。
    fn clear(&mut self) {
        self.selected = None;
        self.promoting = None;
        self.last = None;
        self.sheet.clear();
        self.taken.clear();
        self.notice.clear();
    }

    fn command(&mut self, command: Command) {
        self.played += 1;
        self.timer = 0.0;
        self.selected = None;
        self.promoting = None;
        self.notice.clear();
        for e in self.sim.command(command) {
            match e {
                Event::Moved {
                    number,
                    side,
                    mv,
                    san,
                    ..
                } => {
                    self.last = Some(mv);
                    match (side, self.sheet.last_mut()) {
                        (Side::White, _) => self.sheet.push((number, san, String::new())),
                        (Side::Black, Some(row)) => row.2 = san,
                        // 黒の番から始まる局面
                        (Side::Black, None) => self.sheet.push((number, "...".into(), san)),
                    }
                }
                Event::Captured { side, piece, .. } => self.taken.push(Man { side, piece }),
                Event::DrawOffered { side } => self.notice = format!("{side} offers a draw"),
                Event::DrawDeclined { .. } => self.notice = "draw declined".into(),
                Event::SetUp { .. } => self.clear(),
                Event::Ignored { reason } => self.notice = format!("(ignored: {reason})"),
                // 駒の位置・王手・決着は状態から描く
                Event::Castled { .. }
                | Event::Promoted { .. }
                | Event::Checked { .. }
                | Event::Finished { .. } => {}
            }
        }
    }

    /// 人が今指せるか。
    fn my_turn(&self) -> bool {
        let game = self.sim.state();
        self.script.is_none() && game.end.is_none() && self.people.plays(game.position.turn)
    }

    /// 今できる引き分けの操作。遊び手は提案に応じないので、提案は2人で遊ぶときだけ。
    fn draw_choice(&self) -> Option<Draw> {
        let game = self.sim.state();
        if !self.my_turn() {
            None
        } else if game.claimable().is_some() {
            Some(Draw::Claim)
        } else if game.offer == Some(game.position.turn.other()) {
            Some(Draw::Accept)
        } else if game.offer.is_none() && self.people == People::Both {
            Some(Draw::Offer)
        } else {
            None
        }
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
        if self.people.plays(game.position.turn) {
            return false;
        }
        let mut npc: Npc<Style> = ROSTER[self.bot];
        let Some(command) = ask::<Rules>(&mut npc, &mut self.rng, game, &game.position.turn) else {
            return false;
        };
        self.command(command);
        true
    }

    /// 黒だけを人が持つときは、黒を手前にする。
    fn black_near(&self) -> bool {
        self.script.is_none() && self.people == People::Only(Side::Black)
    }

    /// 升の左上。
    fn corner(&self, at: Square) -> Vec2 {
        let (col, row) = if self.black_near() {
            (7 - at.file(), at.rank())
        } else {
            (at.file(), 7 - at.rank())
        };
        vec2(BOARD_X + col as f32 * CELL, BOARD_Y + row as f32 * CELL)
    }

    /// 画面の点にある升。
    fn square_at(&self, p: Vec2) -> Option<Square> {
        Position::squares().find(|at| {
            let c = self.corner(*at);
            Rect::new(c.x, c.y, CELL, CELL).contains(p)
        })
    }

    /// 選んでいる駒の動ける先。
    fn targets(&self) -> Vec<Square> {
        let Some(from) = self.selected else {
            return Vec::new();
        };
        let moves = self.sim.state().legal_moves();
        let mine = moves.iter().filter(|mv| mv.from == from);
        mine.map(|mv| mv.to).collect()
    }

    /// 昇格の駒を選ぶ札(盤の中央に重ねる)。
    fn promotion_cards(&self) -> Vec<(Rect, Piece)> {
        if self.promoting.is_none() {
            return Vec::new();
        }
        let left = BOARD_X + 2.0 * CELL;
        let card = |i: usize| Rect::new(left + i as f32 * CELL, BOARD_Y + 3.5 * CELL, CELL, CELL);
        let pieces = Piece::PROMOTIONS.into_iter().enumerate();
        pieces.map(|(i, piece)| (card(i), piece)).collect()
    }

    fn click_board(&mut self, m: Vec2) {
        if let Some((from, to)) = self.promoting {
            let hit = self.promotion_cards().into_iter().find(|c| c.0.contains(m));
            match hit {
                Some((_, piece)) => {
                    let promotion = Some(piece);
                    let mv = Move {
                        from,
                        to,
                        promotion,
                    };
                    self.command(Command::Move { mv });
                }
                // 札の外をクリックしたら取り消す
                None => self.promoting = None,
            }
            return;
        }
        let Some(at) = self.square_at(m) else {
            return;
        };
        let game = self.sim.state();
        if let Some(from) = self.selected.filter(|_| self.targets().contains(&at)) {
            let moves = game.legal_moves();
            let found = moves.iter().find(|mv| mv.from == from && mv.to == at);
            match found.copied() {
                Some(mv) if mv.promotion.is_some() => self.promoting = Some((from, at)),
                Some(mv) => self.command(Command::Move { mv }),
                None => {}
            }
            return;
        }
        let man = game.position.at(at);
        let mine = man.is_some_and(|man| man.side == game.position.turn);
        self.selected = Some(at).filter(|at| mine && self.selected != Some(*at));
    }

    fn buttons(&self) -> Vec<(Rect, String, Press)> {
        let mut list = Vec::new();
        if let Some(draw) = self.draw_choice() {
            let label = match draw {
                Draw::Claim => "claim a draw (D)",
                Draw::Accept => "accept the draw (D)",
                Draw::Offer => "offer a draw (D)",
            };
            list.push((label.into(), Press::Draw(draw)));
        }
        if self.script.is_none() {
            if self.my_turn() {
                list.push(("resign (G)".into(), Press::Resign));
            }
            list.push((format!("{} (S)", self.people.label()), Press::People));
            list.push((format!("bot: {} (B)", ROSTER[self.bot].name), Press::Bot));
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
            Press::People if self.script.is_none() => {
                self.people = self.people.next();
                self.selected = None;
                self.promoting = None;
            }
            Press::Bot if self.script.is_none() => self.bot = (self.bot + 1) % ROSTER.len(),
            Press::Draw(draw) => self.command(draw.command()),
            Press::Resign if self.my_turn() => self.command(Command::Resign),
            Press::Restart => self.restart(),
            Press::People | Press::Bot | Press::Resign => {}
        }
    }

    fn update(&mut self, dt: f32) {
        for (key, press) in [
            (KeyCode::S, Some(Press::People)),
            (KeyCode::B, Some(Press::Bot)),
            (KeyCode::D, self.draw_choice().map(Press::Draw)),
            (KeyCode::G, Some(Press::Resign)),
            (KeyCode::R, Some(Press::Restart)),
        ] {
            if let Some(press) = press.filter(|_| is_key_pressed(key)) {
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
            } else if self.my_turn() {
                self.click_board(m);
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
        let p = &self.sim.state().position;
        let targets = self.targets();
        for at in Position::squares() {
            let c = self.corner(at);
            let tint = |color: Color| draw_rectangle(c.x, c.y, CELL, CELL, color);
            tint(if at.is_light() { LIGHT } else { DARK });
            if self.last.is_some_and(|mv| mv.from == at || mv.to == at) {
                tint(Color { a: 0.38, ..ACCENT });
            }
            if self.selected == Some(at) {
                tint(Color::new(0.25, 0.65, 0.45, 0.65));
            }
            let man = p.at(at);
            if man.is_some_and(|m| m.piece == Piece::King && p.in_check(m.side)) {
                tint(DANGER);
            }
            let center = c + CELL / 2.0;
            if let Some(man) = man {
                men::draw_man(man, center, CELL);
            }
            if targets.contains(&at) {
                let mark = Color::new(0.10, 0.50, 0.32, 0.85);
                if man.is_some() {
                    draw_circle_lines(center.x, center.y, CELL * 0.45, 4.0, mark);
                } else {
                    draw_circle(center.x, center.y, CELL * 0.13, mark);
                }
            }
        }
        for i in 0..8 {
            let n = if self.black_near() { 7 - i } else { i };
            let d = (i as f32 + 0.5) * CELL;
            let file = (b'a' + n) as char;
            let bottom = BOARD_Y + 8.0 * CELL + 16.0;
            centered(&file.to_string(), vec2(BOARD_X + d, bottom), 20.0, GRAY);
            let rank = (8 - n).to_string();
            centered(&rank, vec2(17.0, BOARD_Y + d), 20.0, GRAY);
        }
        let mouse = Vec2::from(mouse_position());
        for (rect, piece) in self.promotion_cards() {
            let color = if rect.contains(mouse) { HOVER } else { BUTTON };
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, color);
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, ACCENT);
            let side = p.turn;
            men::draw_man(Man { side, piece }, rect.center(), CELL);
        }
    }

    fn draw_panel(&self) {
        let game = self.sim.state();
        let turn = game.position.turn;
        let text = |s: &str, y: f32, size: f32, color: Color| {
            draw_text(s, PANEL_X, BOARD_Y + y, size, color);
        };
        let (head, sub) = match game.end {
            Some(end) => result(end),
            None if self.paused => ("paused".into(), "Space to go on"),
            None if game.position.in_check(turn) => (format!("{turn} to move"), "check"),
            None => (format!("{turn} to move"), ""),
        };
        let color = if game.end.is_some() { ACCENT } else { WHITE };
        text(&head, 20.0, 28.0, color);
        text(sub, 42.0, 20.0, ACCENT);
        text(&self.notice, 62.0, 18.0, ACCENT);
        // 取られた駒(上が白の駒、下が黒の駒)
        for (row, side) in Side::BOTH.into_iter().enumerate() {
            let men = self.taken.iter().filter(|m| m.side == side);
            for (i, man) in men.enumerate() {
                let x = PANEL_X + 8.0 + i as f32 * 13.0;
                let y = BOARD_Y + 86.0 + row as f32 * 28.0;
                men::draw_man(*man, vec2(x, y), 28.0);
            }
        }
        let start = self.sheet.len().saturating_sub(LOG_LINES);
        for (i, (number, white, black)) in self.sheet[start..].iter().enumerate() {
            let y = BOARD_Y + 158.0 + i as f32 * 20.0;
            draw_text(format!("{number}."), PANEL_X, y, 20.0, GRAY);
            draw_text(white, PANEL_X + 44.0, y, 20.0, LIGHTGRAY);
            draw_text(black, PANEL_X + 124.0, y, 20.0, LIGHTGRAY);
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
        window_title: "omochabox chess".to_string(),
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
    let mut app = App::new(script, People::Only(Side::White), seed);
    loop {
        app.update(get_frame_time().min(0.25));
        app.draw();
        next_frame().await;
    }
}
