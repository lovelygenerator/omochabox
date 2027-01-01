//! frontier の画面(Macroquad)。ここはルールを書かない。やることは次の3つだけ:
//!   1. 見る人の見え方(`view`)を描く(盤・建物・街道・砂嵐・各席・自分の手札)
//!   2. 入力をコマンドに変えて `Runtime::command` に渡す。受理の検査はルールと同じ関数(`check::*`)
//!   3. ほかの席は遊び手(`bot::Builder`)が少し間をおいて動かす(画面の側の相手役)
//!
//! 使い方:
//!   cargo run -p game-boardgame-frontier-view                          # p1 で遊ぶ(3人。ほかは遊び手)
//!   cargo run -p game-boardgame-frontier-view -- --players 4 --seed 7  # 人数と盤のシード
//!   cargo run -p game-boardgame-frontier-view -- --watch               # 全員を遊び手に任せて眺める
//!   cargo run -p game-boardgame-frontier-view -- examples/game/boardgame/frontier/scenarios/play.scn  # 台本を再生
//!   cargo run -p game-boardgame-frontier-view -- <台本> --shot 40 out.png                              # 40 手目を画像に保存
//!
//! 操作(遊ぶとき): 頂点をクリック = 野営地(自分の野営地なら宿場町)/ 辺をクリック = 街道 /
//!   タイルをクリック = 砂嵐を動かす(奪える相手のうち手札の多い席から)/ 右の欄のボタン = サイコロ・買う・手番を終える・
//!   計画カード・交易(資源の + で渡す組・受け取る組を作る)・捨て札・申し出への答え
//! 共通: V = 見る人(p1 → … → 観戦者 → 審判)/ Space = 一時停止 / R = 最初から

use std::str::FromStr;

use game_boardgame_frontier::bot::Builder;
use game_boardgame_frontier::frontier::board::{geometry, Market, EDGES, HEXES, VERTICES};
use game_boardgame_frontier::frontier::rules::{Command, Rules};
use game_boardgame_frontier::frontier::{
    check, view, waiting_for, Answer, BuildingKind, Bundle, Config, EdgeId, Event, Game, HexId,
    Layout, Phase, PlanKind, Resource, Role, Seat, Terrain, VertexId, Victim, View, Visible,
};
use macroquad::prelude::*;
use omochabox::{Arg, Seen, Visibility};
use omochabox_runtime::scenario::{self, Action};
use omochabox_runtime::{Runtime, ValueRuntime};

/// 相手役が1手打つまで(秒)。
const BOT_SECONDS: f32 = 0.35;
/// 台本を再生するとき、1手の間(秒)。
const SCRIPT_SECONDS: f32 = 0.25;
const WIDTH: f32 = 1240.0;
const HEIGHT: f32 = 760.0;
/// 六角形の半径(画面の点)。
const HEX_R: f32 = 58.0;
const CENTER: Vec2 = Vec2::new(360.0, 400.0);
const PANEL_X: f32 = 730.0;
const LOG_LINES: usize = 8;

const GROUND: Color = Color::new(0.30, 0.22, 0.15, 1.0);
const BG: Color = Color::new(0.07, 0.08, 0.10, 1.0);

fn seat_color(s: Seat) -> Color {
    match s.index() {
        0 => Color::new(0.90, 0.30, 0.25, 1.0),
        1 => Color::new(0.30, 0.55, 0.95, 1.0),
        2 => Color::new(0.95, 0.85, 0.30, 1.0),
        _ => Color::new(0.85, 0.85, 0.85, 1.0),
    }
}

fn terrain_color(t: Terrain) -> Color {
    match t {
        Terrain::SaltPan => Color::new(0.90, 0.90, 0.86, 1.0),
        Terrain::Grove => Color::new(0.45, 0.52, 0.25, 1.0),
        Terrain::Weavers => Color::new(0.62, 0.42, 0.62, 1.0),
        Terrain::Oasis => Color::new(0.22, 0.60, 0.62, 1.0),
        Terrain::Mine => Color::new(0.72, 0.42, 0.25, 1.0),
        Terrain::Dunes => Color::new(0.86, 0.74, 0.48, 1.0),
    }
}

/// 盤の格子座標(`Geometry::vertex_xy`。タイルの中心は (2q + r, 3r))を画面の点にする。
fn lattice(x: i32, y: i32) -> Vec2 {
    CENTER + vec2(x as f32 * HEX_R * 0.866, y as f32 * HEX_R * 0.5)
}

fn vertex_pos(x: usize) -> Vec2 {
    // `vertex_xy` は (Y, X) の順(盤の作り方が Y で並べるため)
    let (vy, vx) = geometry().vertex_xy[x];
    lattice(vx, vy)
}

fn hex_pos(h: usize) -> Vec2 {
    let (q, r) = geometry().axial[h];
    lattice(2 * q + r, 3 * r)
}

fn edge_pos(e: usize) -> (Vec2, Vec2) {
    let (a, b) = geometry().ends[e];
    (vertex_pos(a), vertex_pos(b))
}

/// 見る人の順(V で切り替える)。`None` は審判。
fn viewers(players: u8) -> Vec<Option<Role>> {
    let mut out: Vec<Option<Role>> = (0..players as usize)
        .map(|i| Some(Role::Seat(Seat::from_index(i))))
        .collect();
    out.push(Some(Role::Spectator));
    out.push(None);
    out
}

/// 出来事を1行の英語にする(既定のフォントは英数字だけ)。見る人に見えないものは `None`。
fn describe(e: &Event) -> Option<String> {
    Some(match e {
        Event::Camped { seat, at } => format!("{seat} camped at {at}"),
        Event::TrailBuilt { seat, at, .. } => format!("{seat} built a trail at {at}"),
        Event::TownBuilt { seat, at } => format!("{seat} built a town at {at}"),
        Event::TurnStarted { turn, seat } => format!("-- turn {turn}: {seat}"),
        Event::Rolled { seat, sum, .. } => format!("{seat} rolled {sum}"),
        Event::Produced { seat, cards } => format!("{seat} got {cards}"),
        Event::Discarded { seat, cards } => format!("{seat} discarded {cards}"),
        Event::StormMoved { seat, at } => format!("{seat} moved the storm to {at}"),
        Event::Stole {
            thief,
            victim,
            card,
        } => match card {
            Some(c) => format!("{thief} stole {c} from {victim}"),
            None => format!("{thief} stole a card from {victim}"),
        },
        Event::Bought { seat, kind } => match kind {
            Some(k) => format!("{seat} bought a plan card ({k})"),
            None => format!("{seat} bought a plan card"),
        },
        Event::Offered { seat, give, get } => format!("{seat} offers {give} for {get}"),
        Event::Answered { seat, accept } => {
            format!("{seat} {}", if *accept { "accepts" } else { "rejects" })
        }
        Event::Traded { seat, partner, .. } => format!("{seat} traded with {partner}"),
        Event::BankTraded {
            seat,
            give,
            count,
            get,
        } => format!("{seat} traded {count} {give} for 1 {get}"),
        Event::GuardPlayed { seat, .. } => format!("{seat} played a guard"),
        Event::PavingPlayed { seat } => format!("{seat} played paving"),
        Event::PlentyPlayed { seat, cards } => format!("{seat} took {cards} (plenty)"),
        Event::Hoarded { seat, resource, .. } => format!("{seat} hoarded {resource}"),
        Event::TitleChanged { title, to, .. } => format!(
            "{} -> {}",
            match title {
                game_boardgame_frontier::frontier::Title::TradeRoute => "trade route",
                game_boardgame_frontier::frontier::Title::Garrison => "garrison",
            },
            to.map_or("nobody".to_string(), |s| s.to_string())
        ),
        Event::Won { seat, vp } => format!("{seat} WINS with {vp} points"),
        Event::Finished { result, .. } => format!("finished: {result}"),
        Event::Ignored { reason, .. } => format!("(ignored: {reason:?})"),
        _ => return None,
    })
}

/// 台本: コマンドの列(この卓は手番で進むので、ステップを使わない)。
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
    let commands = scenario::parse::<Rules>(source)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .into_iter()
        .filter_map(|line| match line.action {
            Action::Command(c) => Some((line.number, c)),
            _ => None,
        })
        .collect();
    Script { viewer, commands }
}

struct Options {
    script: Option<String>,
    shot: Option<(usize, String)>,
    players: u8,
    seed: u64,
    /// 全員を遊び手に任せて眺める
    watch: bool,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut opts = Options {
        script: None,
        shot: None,
        players: 3,
        seed: 1,
        watch: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--shot" => {
                let n = args
                    .next()
                    .and_then(|t| t.parse().ok())
                    .expect("--shot <手> <png>");
                opts.shot = Some((n, args.next().expect("--shot <手> <png>")));
            }
            "--players" => {
                opts.players = args
                    .next()
                    .and_then(|t| t.parse().ok())
                    .filter(|n| (2..=4).contains(n))
                    .expect("--players 2〜4");
            }
            "--watch" => opts.watch = true,
            "--seed" => {
                opts.seed = args
                    .next()
                    .and_then(|t| t.parse().ok())
                    .expect("--seed <数>")
            }
            _ => opts.script = Some(arg),
        }
    }
    opts
}

/// 右の欄のボタン。
struct Button {
    rect: Rect,
    label: String,
    action: Click,
}

/// ボタンを押したときにすること。
#[derive(Clone)]
enum Click {
    Send(Command),
    AddGive(Resource),
    AddGet(Resource),
    Clear,
}

struct App {
    sim: ValueRuntime<Rules>,
    script: Option<Vec<(usize, Command)>>,
    next: usize,
    viewer: usize,
    viewers: Vec<Option<Role>>,
    log: Vec<String>,
    timer: f32,
    paused: bool,
    /// 人の席(遊ぶときだけ)
    me: Option<Seat>,
    /// 作っている渡す組・受け取る組(交易・捨て札・豊作に使う)
    give: Bundle,
    get: Bundle,
    played: usize,
}

impl App {
    fn new(opts: &Options, script: Option<&Script>) -> Self {
        let game = match script {
            Some(_) => Game::default(),
            None => Game::new(Config {
                players: opts.players,
                seed: opts.seed,
                layout: Layout::Random,
                target: 10,
                max_turns: 0,
            }),
        };
        let players = if script.is_some() { 4 } else { opts.players };
        let viewers = viewers(players);
        let start = script.map_or(Some(Role::Seat(Seat::P1)), |s| s.viewer);
        App {
            sim: ValueRuntime::from_state(game),
            script: script.map(|s| s.commands.clone()),
            next: 0,
            viewer: viewers.iter().position(|v| *v == start).unwrap_or(0),
            viewers,
            log: Vec::new(),
            timer: 0.0,
            paused: false,
            me: (script.is_none() && !opts.watch).then_some(Seat::P1),
            give: Bundle::EMPTY,
            get: Bundle::EMPTY,
            played: 0,
        }
    }

    fn viewer(&self) -> Option<Role> {
        self.viewers[self.viewer.min(self.viewers.len() - 1)]
    }

    fn command(&mut self, c: Command) {
        let events = self.sim.command(c);
        self.played += 1;
        let viewer = self.viewer();
        for e in events {
            let shown = match Rules::event_scope(&e).seen_by(viewer.as_ref()) {
                Seen::Hidden => continue,
                Seen::Same => e,
                Seen::Other(e) => e,
            };
            if let Some(line) = describe(&shown) {
                self.log.push(line);
            }
        }
        // 台本の setup で人数が変わったら、見る人の並びも合わせる
        let players = self.sim.state().players() as u8;
        if self.viewers.len() != players as usize + 2 {
            self.viewers = viewers(players);
        }
    }

    /// 1手進める(台本の次の手か、相手役の手)。進めたら真。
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
        let me = self.me;
        let bot = waiting_for(game)
            .into_iter()
            .filter(|s| Some(*s) != me)
            .find_map(|s| Builder::decide(&view(game, Some(Role::Seat(s))), s));
        match bot {
            Some(c) => {
                self.command(c);
                true
            }
            None => false,
        }
    }

    fn update(&mut self, dt: f32) {
        if is_key_pressed(KeyCode::Space) {
            self.paused = !self.paused;
        }
        if is_key_pressed(KeyCode::V) {
            self.viewer = (self.viewer + 1) % self.viewers.len();
        }
        if !self.paused {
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
        if self.me.is_some() {
            self.board_click();
        }
    }

    /// 盤のクリック: 頂点 → 野営地か宿場町、辺 → 街道、タイル → 砂嵐。受理の検査はルールと同じ関数。
    fn board_click(&mut self) {
        let Some(me) = self.me else { return };
        if !is_mouse_button_pressed(MouseButton::Left) {
            return;
        }
        let m = Vec2::from(mouse_position());
        let v = view(self.sim.state(), Some(Role::Seat(me)));
        let near_vertex = (0..VERTICES)
            .map(|x| (vertex_pos(x).distance(m), x))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(d, _)| *d < 14.0);
        if let Some((_, x)) = near_vertex {
            let at = VertexId::from_index(x);
            if check::town(&v, me, at).is_ok() {
                self.command(Command::Town { seat: me, at });
            } else {
                self.command(Command::Camp { seat: me, at });
            }
            return;
        }
        let near_edge = (0..EDGES)
            .map(|e| {
                let (a, b) = edge_pos(e);
                ((a + b) / 2.0).distance(m)
            })
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d < 14.0);
        if let Some((e, _)) = near_edge {
            self.command(Command::Trail {
                seat: me,
                at: EdgeId::from_index(e),
            });
            return;
        }
        let near_hex = (0..HEXES)
            .map(|h| (hex_pos(h).distance(m), h))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(d, _)| *d < HEX_R * 0.8);
        if let Some((_, h)) = near_hex {
            if matches!(v.phase, Phase::Storm { .. }) {
                let victim = check::raid_targets(&v, me, h)
                    .into_iter()
                    .max_by_key(|s| (v.hand_count(*s), std::cmp::Reverse(*s)))
                    .map_or(Victim::Nobody, Victim::Seat);
                self.command(Command::Raid {
                    seat: me,
                    at: HexId::from_index(h),
                    victim,
                });
            }
        }
    }

    /// 右の欄のボタン(人の席が今できる操作だけ)。
    fn buttons(&self) -> Vec<Button> {
        let Some(me) = self.me else {
            return Vec::new();
        };
        let v = view(self.sim.state(), Some(Role::Seat(me)));
        let mut actions: Vec<(String, Click)> = Vec::new();
        let mut send = |ok: bool, label: &str, c: Command| {
            if ok {
                actions.push((label.to_string(), Click::Send(c)));
            }
        };
        send(
            check::roll(&v, me).is_ok(),
            "roll",
            Command::Roll { seat: me },
        );
        send(
            check::buy(&v, me).is_ok(),
            "buy plan",
            Command::Buy { seat: me },
        );
        send(
            check::pass(&v, me).is_ok(),
            "end turn",
            Command::Pass { seat: me },
        );
        send(
            check::plan(&v, me, PlanKind::Guard).is_ok(),
            "guard",
            Command::Guard { seat: me },
        );
        send(
            check::plan(&v, me, PlanKind::Paving).is_ok(),
            "paving",
            Command::Paving { seat: me },
        );
        send(
            check::plenty(&v, me, self.get).is_ok(),
            "plenty (get)",
            Command::Plenty {
                seat: me,
                cards: self.get,
            },
        );
        if let Some(r) = self.get.cards().first() {
            send(
                check::plan(&v, me, PlanKind::Hoard).is_ok() && self.get.total() == 1,
                "hoard (get)",
                Command::Hoard {
                    seat: me,
                    resource: *r,
                },
            );
        }
        send(
            check::answer(&v, me, true).is_ok(),
            "accept",
            Command::Accept { seat: me },
        );
        send(
            check::answer(&v, me, false).is_ok(),
            "reject",
            Command::Reject { seat: me },
        );
        for i in 0..v.players() {
            let partner = Seat::from_index(i);
            send(
                check::deal(&v, me, partner).is_ok(),
                &format!("deal {partner}"),
                Command::Deal { seat: me, partner },
            );
        }
        send(
            check::withdraw(&v, me).is_ok(),
            "withdraw",
            Command::Withdraw { seat: me },
        );
        send(
            check::discard(&v, me, self.give).is_ok(),
            "discard (give)",
            Command::Discard {
                seat: me,
                cards: self.give,
            },
        );
        send(
            check::offer(&v, me, self.give, self.get).is_ok(),
            "offer",
            Command::Offer {
                seat: me,
                give: self.give,
                get: self.get,
            },
        );
        if let (Some(give), Some(get)) = (self.give.cards().first(), self.get.cards().first()) {
            send(
                check::bank(&v, me, *give, *get).is_ok() && self.get.total() == 1,
                "bank",
                Command::Bank {
                    seat: me,
                    give: *give,
                    get: *get,
                },
            );
        }
        // 組を作る: 資源ごとに「渡す +」「受け取る +」
        let mut builders: Vec<(String, Click)> = Vec::new();
        for r in Resource::ALL {
            builders.push((format!("give +{r}"), Click::AddGive(*r)));
            builders.push((format!("get +{r}"), Click::AddGet(*r)));
        }
        builders.push(("clear".into(), Click::Clear));
        let mut out = Vec::new();
        for (row, list) in [(500.0, actions), (620.0, builders)] {
            for (i, (label, action)) in list.into_iter().enumerate() {
                let (col, line) = (i % 3, i / 3);
                out.push(Button {
                    rect: Rect::new(
                        PANEL_X + col as f32 * 160.0,
                        row + line as f32 * 30.0,
                        154.0,
                        26.0,
                    ),
                    label,
                    action,
                });
            }
        }
        out
    }

    fn click_buttons(&mut self) {
        if !is_mouse_button_pressed(MouseButton::Left) {
            return;
        }
        let m = Vec2::from(mouse_position());
        let hit = self
            .buttons()
            .into_iter()
            .find(|b| b.rect.contains(m))
            .map(|b| b.action);
        match hit {
            Some(Click::Send(c)) => {
                self.command(c);
                self.give = Bundle::EMPTY;
                self.get = Bundle::EMPTY;
            }
            Some(Click::AddGive(r)) => self.give.add(r, 1),
            Some(Click::AddGet(r)) => self.get.add(r, 1),
            Some(Click::Clear) => {
                self.give = Bundle::EMPTY;
                self.get = Bundle::EMPTY;
            }
            None => {}
        }
    }

    fn draw(&self) {
        clear_background(BG);
        let v = view(self.sim.state(), self.viewer());
        draw_circle(CENTER.x, CENTER.y, HEX_R * 5.2, GROUND);
        self.draw_board(&v);
        self.draw_panel(&v);
    }

    fn draw_board(&self, v: &View) {
        for h in 0..HEXES {
            let c = hex_pos(h);
            draw_poly(
                c.x,
                c.y,
                6,
                HEX_R - 1.0,
                30.0,
                terrain_color(v.board.terrain[h]),
            );
            let n = v.board.number[h];
            if n > 0 {
                let hot = n == 6 || n == 8;
                draw_circle(c.x, c.y, 15.0, Color::new(0.95, 0.92, 0.82, 1.0));
                let text = n.to_string();
                let size = measure_text(&text, None, 24, 1.0);
                draw_text(
                    &text,
                    c.x - size.width / 2.0,
                    c.y + 7.0,
                    24.0,
                    if hot { RED } else { BLACK },
                );
            }
            draw_text(
                HexId::from_index(h).to_string(),
                c.x - 12.0,
                c.y - 22.0,
                16.0,
                Color::new(0.0, 0.0, 0.0, 0.5),
            );
            if HexId::from_index(h) == v.storm {
                draw_circle(c.x + 22.0, c.y + 18.0, 10.0, BLACK);
            }
        }
        // 市場
        for (e, market) in &v.board.markets {
            let Some(e) = e.index() else { continue };
            let (a, b) = edge_pos(e);
            let mid = (a + b) / 2.0;
            let out = (mid - CENTER).normalize() * 22.0;
            let label = match market {
                Market::Any => "3:1".to_string(),
                Market::Only(r) => format!("2:1 {r}"),
            };
            draw_line(a.x, a.y, mid.x + out.x, mid.y + out.y, 2.0, WHITE);
            draw_line(b.x, b.y, mid.x + out.x, mid.y + out.y, 2.0, WHITE);
            draw_text(
                &label,
                mid.x + out.x * 1.6 - 18.0,
                mid.y + out.y * 1.6,
                16.0,
                WHITE,
            );
        }
        // 街道
        for (e, edge) in v.edges.iter().enumerate() {
            if let Some(s) = *edge {
                let (a, b) = edge_pos(e);
                draw_line(a.x, a.y, b.x, b.y, 7.0, BLACK);
                draw_line(a.x, a.y, b.x, b.y, 5.0, seat_color(s));
            }
        }
        // 建物と空いた頂点
        for (x, vertex) in v.vertices.iter().enumerate() {
            let p = vertex_pos(x);
            match *vertex {
                Some(b) => {
                    let r = if b.kind == BuildingKind::Town {
                        11.0
                    } else {
                        7.0
                    };
                    draw_rectangle(
                        p.x - r - 1.0,
                        p.y - r - 1.0,
                        r * 2.0 + 2.0,
                        r * 2.0 + 2.0,
                        BLACK,
                    );
                    draw_rectangle(p.x - r, p.y - r, r * 2.0, r * 2.0, seat_color(b.owner));
                }
                None => draw_circle(p.x, p.y, 2.0, Color::new(1.0, 1.0, 1.0, 0.35)),
            }
        }
    }

    fn draw_panel(&self, v: &View) {
        let mut y = 28.0;
        let line = |y: &mut f32, text: &str, color: Color| {
            draw_text(text, PANEL_X, *y, 18.0, color);
            *y += 19.0;
        };
        let viewer = self
            .viewer()
            .map_or("referee".to_string(), |r| r.to_string());
        line(
            &mut y,
            &format!("view: {viewer}   turn {}   target {}", v.turn, v.target),
            WHITE,
        );
        let phase = match &v.phase {
            Phase::Setup { .. } => "setup".to_string(),
            Phase::BeforeRoll => "before roll".into(),
            Phase::Discard { .. } => "discard".into(),
            Phase::Storm { .. } => "move the storm".into(),
            Phase::Main => "main".into(),
            Phase::Trade { offer } => format!(
                "offer: {} gives {} for {}",
                offer.from, offer.give, offer.get
            ),
            Phase::FreeTrails { left, .. } => format!("free trails ({left})"),
            Phase::Over { result } => format!("over: {result}"),
        };
        let waiting: Vec<String> = waiting_for(self.sim.state())
            .iter()
            .map(|s| s.to_string())
            .collect();
        line(
            &mut y,
            &format!("{phase}   waiting: {}", waiting.join(" ")),
            YELLOW,
        );
        y += 6.0;
        for (i, s) in v.seats.iter().enumerate() {
            let seat = Seat::from_index(i);
            let mut text = format!(
                "{seat} vp {} cards {} plans {} guards {} trail {}",
                s.vp.unwrap_or(s.public_vp),
                s.hand_count,
                s.ready_count + s.fresh_count,
                s.guards,
                s.trail_length
            );
            if v.route == Some(seat) {
                text.push_str("  [route]");
            }
            if v.garrison == Some(seat) {
                text.push_str("  [garrison]");
            }
            if v.current == seat {
                text.push_str("  <");
            }
            line(&mut y, &text, seat_color(seat));
            if let Some(h) = s.hand {
                let plans: Vec<String> = s
                    .ready
                    .iter()
                    .flatten()
                    .chain(s.fresh.iter().flatten())
                    .map(|k| k.to_string())
                    .collect();
                line(
                    &mut y,
                    &format!("   hand {h} [{}]", plans.join(" ")),
                    LIGHTGRAY,
                );
            }
            if let Phase::Trade { offer } = &v.phase {
                let a = match offer.answers[i] {
                    Answer::Pending => "...",
                    Answer::Accepted => "yes",
                    Answer::Rejected => "no",
                };
                if offer.from != seat && i < v.players() {
                    line(&mut y, &format!("     answer: {a}"), LIGHTGRAY);
                }
            }
        }
        line(
            &mut y,
            &format!("bank {}   deck {}", v.bank, v.deck_len),
            GRAY,
        );
        y += 8.0;
        let start = self.log.len().saturating_sub(LOG_LINES);
        for text in &self.log[start..] {
            line(&mut y, text, Color::new(0.8, 0.85, 0.9, 1.0));
        }
        if self.me.is_some() {
            draw_text(
                format!("give {}   get {}", self.give, self.get),
                PANEL_X,
                490.0,
                20.0,
                WHITE,
            );
            for b in self.buttons() {
                draw_rectangle(
                    b.rect.x,
                    b.rect.y,
                    b.rect.w,
                    b.rect.h,
                    Color::new(0.2, 0.24, 0.3, 1.0),
                );
                draw_text(&b.label, b.rect.x + 6.0, b.rect.y + 18.0, 18.0, WHITE);
            }
            draw_text(
                "click: vertex = camp/town, edge = trail, tile = storm   V: view   R: restart",
                12.0,
                HEIGHT - 12.0,
                18.0,
                GRAY,
            );
        }
        if self.paused {
            draw_text("[PAUSED]", 12.0, 24.0, 24.0, WHITE);
        }
    }
}

fn window_conf() -> Conf {
    Conf {
        window_title: "omochabox frontier".to_string(),
        window_width: WIDTH as i32,
        window_height: HEIGHT as i32,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let opts = options();
    let script = read_script(opts.script.as_deref())
        .await
        .map(|(path, source)| load_script(&path, &source));
    let mut app = App::new(&opts, script.as_ref());
    loop {
        if let Some((n, path)) = &opts.shot {
            // 画像保存: 1フレーム1手進め、指定の手で保存して終了
            if app.played < *n && app.advance() {
                app.draw();
                next_frame().await;
                continue;
            }
            // 最初のフレームは文字の画像がまだそろわないので、2フレーム描いてから保存する
            for _ in 0..2 {
                app.draw();
                next_frame().await;
            }
            app.draw();
            get_screen_data().export_png(path);
            break;
        }
        if is_key_pressed(KeyCode::R) {
            app = App::new(&opts, script.as_ref());
        }
        app.click_buttons();
        app.update(get_frame_time().min(0.25));
        app.draw();
        next_frame().await;
    }
}
