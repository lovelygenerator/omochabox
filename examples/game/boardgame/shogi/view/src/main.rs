//! 将棋の画面(Macroquad)。ここはルールを書かない。やることは次の3つだけ:
//!   1. 状態を描く(盤・駒・持ち駒・王手・最後の手・棋譜)
//!   2. 入力をコマンドに変えて `Runtime::command` に渡す。動ける升・打てる升はルールの `Shogi::legal_moves` に聞く
//!   3. 人の席でない側は遊び手(`bot::best`)が少し間をおいて指す(画面の側の相手役。入玉宣言はしない)
//!
//! 使い方:
//!   cargo run -p game-boardgame-shogi-view                                                        # 自分で遊ぶ
//!   cargo run -p game-boardgame-shogi-view -- examples/game/boardgame/shogi/scenarios/oldest.scn  # 台本を再生
//!   cargo run -p game-boardgame-shogi-view -- [<台本>] --shot 20 out.png                          # 20 手目を画像に保存
//!
//! 操作: 駒か持ち駒をクリック → 先の升をクリック(成るかを選べるときは、出てくる2つの駒から選ぶ)/
//!   S = 人の席(先手 → 後手 → 2人とも → 遊び手どうし)/ B = 遊び手の強さ / D = 入玉宣言(できるときだけ)/
//!   G = 投了 / Space = 一時停止 / R = 最初から(右の欄のボタンでも同じ)

mod men;

use game_boardgame_shogi::bot::{best, Strategy};
use game_boardgame_shogi::shogi::rules::{Command, Rules};
use game_boardgame_shogi::shogi::{
    End, Event, Man, Move, Piece, Position, Reason, Shogi, Side, Square,
};
use macroquad::prelude::*;
use omochabox::{Arg, Rng};
use omochabox_runtime::scenario::{self, Action};
use omochabox_runtime::{Runtime, ValueRuntime};

/// 遊び手が指すまで(秒)。
const BOT_SECONDS: f32 = 0.5;
/// 台本の1手の間隔(秒)。
const SCRIPT_SECONDS: f32 = 0.6;
const WIDTH: f32 = 930.0;
const HEIGHT: f32 = 540.0;
const CELL: f32 = 54.0;
const BOARD_X: f32 = 102.0;
const BOARD_Y: f32 = 34.0;
const BOARD: f32 = 9.0 * CELL;
/// 持ち駒の台(左が向こう側、右が手前)。
const FAR_X: f32 = 14.0;
const NEAR_X: f32 = 618.0;
const HAND_W: f32 = 76.0;
const PANEL_X: f32 = 708.0;
const PANEL_W: f32 = 208.0;
/// 棋譜に出す手の数。
const LOG_LINES: usize = 10;

const BG: Color = Color::new(0.08, 0.10, 0.12, 1.0);
const WOOD: Color = Color::new(0.85, 0.67, 0.40, 1.0);
const LINE: Color = Color::new(0.25, 0.17, 0.09, 1.0);
const STAND: Color = Color::new(0.33, 0.25, 0.18, 1.0);
const PICKED: Color = Color::new(0.25, 0.65, 0.45, 0.65);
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
            People::Only(Side::Sente) => People::Only(Side::Gote),
            People::Only(Side::Gote) => People::Both,
            People::Both => People::Nobody,
            People::Nobody => People::Only(Side::Sente),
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
    Strength,
    Declare,
    Resign,
    Restart,
}

/// 選んでいる駒。
#[derive(Clone, Copy, PartialEq)]
enum Picked {
    /// 盤の駒
    Man(Square),
    /// 持ち駒
    Held(Piece),
}

impl Picked {
    /// この駒の手か。
    fn owns(self, mv: &Move) -> bool {
        match (self, mv) {
            (Picked::Man(at), Move::Go { from, .. }) => at == *from,
            (Picked::Held(held), Move::Drop { piece, .. }) => held == *piece,
            _ => false,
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
        Reason::NoMoves => "no legal moves",
        Reason::Resign => "resignation",
        Reason::Repetition => "repetition (4 times)",
        Reason::PerpetualCheck => "perpetual check",
        Reason::Declaration => "entering king (31+)",
        Reason::Impasse => "entering king (24-30)",
        Reason::MoveLimit => "500 moves",
    };
    (text, reason)
}

struct App {
    sim: ValueRuntime<Rules>,
    kanji: Font,
    /// 台本(自分で遊ぶときは `None`)と、次の手
    script: Option<Vec<(usize, Command)>>,
    next: usize,
    people: People,
    strategy: Strategy,
    rng: Rng,
    timer: f32,
    paused: bool,
    played: usize,
    selected: Option<Picked>,
    /// 成るかを選ぶ待ち(元の升・先の升)
    promoting: Option<(Square, Square)>,
    last: Option<Move>,
    /// 棋譜: 何手目かと表記
    sheet: Vec<(u16, String)>,
    /// 受け付けなかった理由
    notice: String,
}

impl App {
    fn new(script: Option<Vec<(usize, Command)>>, people: People, seed: u64) -> Self {
        App {
            sim: ValueRuntime::from_state(Shogi::default()),
            kanji: men::load_kanji(),
            script,
            next: 0,
            people,
            strategy: Strategy::Reader,
            rng: Rng::new(seed),
            timer: 0.0,
            paused: false,
            played: 0,
            selected: None,
            promoting: None,
            last: None,
            sheet: Vec::new(),
            notice: String::new(),
        }
    }

    /// 席と強さはそのままで、始めの局面に戻す。
    fn restart(&mut self) {
        self.sim = ValueRuntime::from_state(Shogi::default());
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
                    number, mv, kifu, ..
                }
                | Event::Dropped {
                    number, mv, kifu, ..
                } => {
                    self.last = Some(mv);
                    self.sheet.push((number, kifu));
                }
                Event::SetUp { .. } => self.clear(),
                Event::Ignored { reason } => self.notice = format!("(ignored: {reason})"),
                // 駒の位置・持ち駒・王手・決着は状態から描く
                Event::Captured { .. }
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

    /// 今宣言したときの結果。できなければ `None`。
    fn declaration(&self) -> Option<End> {
        self.sim
            .state()
            .declaration()
            .ok()
            .filter(|_| self.my_turn())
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
        let moves = best(game, self.strategy);
        if moves.is_empty() {
            return false;
        }
        let mv = self.rng.pick(&moves);
        self.command(Command::Move { mv });
        true
    }

    /// 手前の側。後手だけを人が持つときは、後手を手前にする。
    fn near(&self) -> Side {
        match self.people {
            People::Only(side) if self.script.is_none() => side,
            _ => Side::Sente,
        }
    }

    /// 升の左上。
    fn corner(&self, at: Square) -> Vec2 {
        let (col, row) = match self.near() {
            Side::Sente => (9 - at.file(), at.rank() - 1),
            Side::Gote => (at.file() - 1, 9 - at.rank()),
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

    /// 持ち駒の置き場所(種類ごと)。手前の側は右の台の下、向こう側は左の台の上に寄せる。
    fn stand(&self, side: Side) -> Vec<(Rect, Piece, u8)> {
        let hands = &self.sim.state().position.hands;
        let near = side == self.near();
        let slots = Piece::HAND.into_iter().enumerate();
        slots
            .map(|(i, piece)| {
                let (x, y) = if near {
                    (NEAR_X, BOARD_Y + BOARD - (7 - i) as f32 * CELL)
                } else {
                    (FAR_X, BOARD_Y + (6 - i) as f32 * CELL)
                };
                let rect = Rect::new(x, y, HAND_W, CELL);
                (rect, piece, hands.count(side, piece))
            })
            .collect()
    }

    /// 選んでいる駒の行ける先。
    fn targets(&self) -> Vec<Square> {
        let Some(picked) = self.selected else {
            return Vec::new();
        };
        let moves = self.sim.state().legal_moves();
        let mine = moves.iter().filter(|mv| picked.owns(mv));
        mine.map(|mv| mv.to()).collect()
    }

    /// 成るかを選ぶ札(盤の中央に重ねる)。
    fn promotion_cards(&self) -> Vec<(Rect, Man, bool)> {
        let man = self
            .promoting
            .and_then(|(from, _)| self.sim.state().position.at(from));
        let Some(man) = man else {
            return Vec::new();
        };
        let size = CELL * 1.5;
        let middle = vec2(BOARD_X, BOARD_Y) + BOARD / 2.0;
        let card = |x: f32| Rect::new(middle.x + x, middle.y - size / 2.0, size, size);
        let grown = Man {
            promoted: true,
            ..man
        };
        vec![(card(-size), grown, true), (card(0.0), man, false)]
    }

    fn click_board(&mut self, m: Vec2) {
        if let Some((from, to)) = self.promoting {
            let hit = self.promotion_cards().into_iter().find(|c| c.0.contains(m));
            match hit {
                Some((_, _, promote)) => {
                    let mv = Move::Go { from, to, promote };
                    self.command(Command::Move { mv });
                }
                // 札の外をクリックしたら取り消す
                None => self.promoting = None,
            }
            return;
        }
        let game = self.sim.state();
        let turn = game.position.turn;
        let at = self.square_at(m);
        if let (Some(picked), Some(at)) = (self.selected, at) {
            let moves = game.legal_moves();
            let found: Vec<Move> = moves
                .into_iter()
                .filter(|mv| picked.owns(mv) && mv.to() == at)
                .collect();
            match found[..] {
                [] => {}
                [mv] => return self.command(Command::Move { mv }),
                // 成る手と成らない手の両方がある
                _ => {
                    if let Picked::Man(from) = picked {
                        self.promoting = Some((from, at));
                    }
                    return;
                }
            }
        }
        let on_board = at.filter(|at| game.position.at(*at).is_some_and(|man| man.side == turn));
        let in_hand = || {
            let stand = self.stand(turn).into_iter();
            let mut hit = stand.filter(|(rect, _, n)| *n > 0 && rect.contains(m));
            hit.next().map(|(_, piece, _)| Picked::Held(piece))
        };
        let picked = on_board.map(Picked::Man).or_else(in_hand);
        self.selected = picked.filter(|p| self.selected != Some(*p));
    }

    fn buttons(&self) -> Vec<(Rect, String, Press)> {
        let mut list = Vec::new();
        if let Some(end) = self.declaration() {
            let result = if end.winner.is_some() { "win" } else { "draw" };
            list.push((format!("declare a {result} (D)"), Press::Declare));
        }
        if self.script.is_none() {
            if self.my_turn() {
                list.push(("resign (G)".into(), Press::Resign));
            }
            list.push((format!("{} (S)", self.people.label()), Press::People));
            list.push((format!("bot: {} (B)", self.strategy), Press::Strength));
        }
        list.push(("restart (R)".into(), Press::Restart));
        // 下から積む
        let top = BOARD_Y + BOARD - list.len() as f32 * 36.0 + 6.0;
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
            Press::Strength if self.script.is_none() => {
                let all = Strategy::ALL;
                let i = all.iter().position(|s| *s == self.strategy).unwrap_or(0);
                self.strategy = all[(i + 1) % all.len()];
            }
            Press::Declare if self.declaration().is_some() => self.command(Command::Declare),
            Press::Resign if self.my_turn() => self.command(Command::Resign),
            Press::Restart => self.restart(),
            Press::People | Press::Strength | Press::Declare | Press::Resign => {}
        }
    }

    fn update(&mut self, dt: f32) {
        for (key, press) in [
            (KeyCode::S, Press::People),
            (KeyCode::B, Press::Strength),
            (KeyCode::D, Press::Declare),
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
        for side in Side::BOTH {
            self.draw_stand(side);
        }
        self.draw_cards();
        self.draw_panel();
    }

    fn draw_man(&self, man: Man, at: Vec2, size: f32) {
        men::draw_man(&self.kanji, man, at, size, man.side != self.near());
    }

    fn draw_board(&self) {
        let p = &self.sim.state().position;
        let targets = self.targets();
        draw_rectangle(BOARD_X, BOARD_Y, BOARD, BOARD, WOOD);
        for at in Position::squares() {
            let c = self.corner(at);
            let tint = |color: Color| draw_rectangle(c.x, c.y, CELL, CELL, color);
            let moved =
                |mv: Move| mv.to() == at || matches!(mv, Move::Go { from, .. } if from == at);
            if self.last.is_some_and(moved) {
                tint(Color { a: 0.45, ..ACCENT });
            }
            if self.selected == Some(Picked::Man(at)) {
                tint(PICKED);
            }
            let man = p.at(at);
            if man.is_some_and(|m| m.piece == Piece::King && p.in_check(m.side)) {
                tint(DANGER);
            }
            let center = c + CELL / 2.0;
            if let Some(man) = man {
                self.draw_man(man, center, CELL);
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
        for i in 0..=9 {
            let d = i as f32 * CELL;
            let width = if i % 9 == 0 { 3.0 } else { 1.0 };
            draw_line(
                BOARD_X + d,
                BOARD_Y,
                BOARD_X + d,
                BOARD_Y + BOARD,
                width,
                LINE,
            );
            draw_line(
                BOARD_X,
                BOARD_Y + d,
                BOARD_X + BOARD,
                BOARD_Y + d,
                width,
                LINE,
            );
        }
        // 筋(上)と段(右)。段は台本の表記に合わせて a〜i
        for i in 0..9 {
            let d = (i as f32 + 0.5) * CELL;
            let (file, rank) = match self.near() {
                Side::Sente => (9 - i, i),
                Side::Gote => (i + 1, 8 - i),
            };
            centered(&file.to_string(), vec2(BOARD_X + d, 20.0), 20.0, GRAY);
            let letter = char::from(b'a' + rank).to_string();
            centered(
                &letter,
                vec2(BOARD_X + BOARD + 13.0, BOARD_Y + d),
                20.0,
                GRAY,
            );
        }
    }

    fn draw_stand(&self, side: Side) {
        let slots = self.stand(side);
        let top = slots.iter().map(|s| s.0.y).fold(f32::MAX, f32::min);
        draw_rectangle(slots[0].0.x, top, HAND_W, 7.0 * CELL, STAND);
        let picking = self.sim.state().position.turn == side;
        for (rect, piece, n) in slots.into_iter().filter(|s| s.2 > 0) {
            if picking && self.selected == Some(Picked::Held(piece)) {
                draw_rectangle(rect.x, rect.y, rect.w, rect.h, PICKED);
            }
            let man = Man {
                side,
                piece,
                promoted: false,
            };
            let center = vec2(rect.x + CELL / 2.0, rect.y + CELL / 2.0);
            self.draw_man(man, center, CELL);
            if n > 1 {
                draw_text(n.to_string(), rect.x + CELL, rect.y + 33.0, 22.0, WHITE);
            }
        }
    }

    fn draw_cards(&self) {
        let mouse = Vec2::from(mouse_position());
        for (rect, man, _) in self.promotion_cards() {
            let color = if rect.contains(mouse) { HOVER } else { BUTTON };
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, color);
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, ACCENT);
            men::draw_man(&self.kanji, man, rect.center(), rect.w * 0.9, false);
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
            None if game.in_check() => (format!("{turn} to move"), "check"),
            None => (format!("{turn} to move"), ""),
        };
        let color = if game.end.is_some() { ACCENT } else { WHITE };
        text(&head, 20.0, 28.0, color);
        text(sub, 42.0, 20.0, ACCENT);
        text(&self.notice, 62.0, 18.0, ACCENT);
        let start = self.sheet.len().saturating_sub(LOG_LINES);
        for (i, (number, kifu)) in self.sheet[start..].iter().enumerate() {
            let y = BOARD_Y + 96.0 + i as f32 * 23.0;
            draw_text(number.to_string(), PANEL_X, y, 20.0, GRAY);
            let at = vec2(PANEL_X + 44.0, y);
            men::draw_kanji(&self.kanji, kifu, at, 18, LIGHTGRAY);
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
        window_title: "omochabox shogi".to_string(),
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
    let mut app = App::new(script, People::Only(Side::Sente), seed);
    loop {
        app.update(get_frame_time().min(0.25));
        app.draw();
        next_frame().await;
    }
}
