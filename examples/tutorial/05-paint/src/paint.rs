//! 2人の陣取りのルール(SPEC 3〜9 章)。

pub mod sync;

use omochabox::Rng;
use omochabox_kit::{Coord, Grid};

/// 盤の横幅。
pub const W: u8 = 16;
/// 盤の縦幅。
pub const H: u8 = 12;
/// 盤の格子(`Pos` で引く。行は y の小さいほうから)。
pub type Board<T> = Grid<T, { W as usize }, { H as usize }>;
/// ダッシュでなければ、筆はこのティックごとに1マス進む。
pub const MOVE_EVERY: u32 = 3;
/// ダッシュの長さ(ティック)。
pub const DASH_TICKS: u8 = 10;
/// ダッシュを使った後、次に使えるまで(ティック)。
pub const DASH_COOLDOWN: u8 = 60;
/// 対戦の長さ(ティック)。
pub const GAME_TICKS: u32 = 600;
/// 岩の組の数(点対称に2マスずつ)。
pub const ROCK_PAIRS: usize = 4;

/// 席(`p1` / `p2`)。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, omochabox::Arg)]
#[arg(prefix = "p", offset = 1, max = 2, what = "席")]
pub struct Seat(pub u8);

impl Seat {
    /// 1人目。
    pub const P1: Seat = Seat(0);
    /// 2人目。
    pub const P2: Seat = Seat(1);
    /// 2人とも(席の順)。
    pub const BOTH: [Seat; 2] = [Seat::P1, Seat::P2];

    /// 添字。
    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    /// 相手。
    pub fn other(self) -> Seat {
        Seat(1 - self.0)
    }
}

/// 向き。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Dir {
    /// 上(y + 1)
    #[arg(alias = "u")]
    Up,
    /// 下(y − 1)
    #[arg(alias = "d")]
    Down,
    /// 左(x − 1)
    #[arg(alias = "l")]
    Left,
    /// 右(x + 1)
    #[arg(alias = "r")]
    Right,
}

impl Dir {
    /// 逆向き(点対称に映すと向きは逆になる)。
    pub fn opposite(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }
}

/// マスの位置(x は左から 0〜15、y は下から 0〜11)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    /// 横
    pub x: u8,
    /// 縦
    pub y: u8,
}

impl Coord for Pos {
    fn xy(self) -> (i32, i32) {
        (i32::from(self.x), i32::from(self.y))
    }
    fn from_xy(x: i32, y: i32) -> Self {
        Pos {
            x: x as u8,
            y: y as u8,
        }
    }
}

impl Pos {
    /// 点対称の位置。
    pub fn mirror(self) -> Pos {
        Pos {
            x: W - 1 - self.x,
            y: H - 1 - self.y,
        }
    }

    /// 1マス先(盤の外なら `None`)。
    pub fn step(self, dir: Dir) -> Option<Pos> {
        let p = match dir {
            Dir::Up => Pos {
                x: self.x,
                y: self.y + 1,
            },
            Dir::Down => Pos {
                x: self.x,
                y: self.y.checked_sub(1)?,
            },
            Dir::Left => Pos {
                x: self.x.checked_sub(1)?,
                y: self.y,
            },
            Dir::Right => Pos {
                x: self.x + 1,
                y: self.y,
            },
        };
        (p.x < W && p.y < H).then_some(p)
    }
}

/// マス。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cell {
    /// 空き
    #[default]
    Empty,
    /// 塗られた
    Painted(Seat),
    /// 岩
    Rock,
}

/// 筆。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Brush {
    /// 位置
    pub at: Pos,
    /// 向き
    pub dir: Dir,
    /// 次に進むときの向き(`turn` が決める)
    pub next_dir: Dir,
    /// ダッシュの残り(0〜10)
    pub dash: u8,
    /// ダッシュを使えるまで(0〜60)
    pub cooldown: u8,
}

impl Brush {
    fn new(at: Pos, dir: Dir) -> Self {
        Brush {
            at,
            dir,
            next_dir: dir,
            dash: 0,
            cooldown: 0,
        }
    }

    /// 点対称に映した筆。
    pub fn mirror(self) -> Brush {
        Brush {
            at: self.at.mirror(),
            dir: self.dir.opposite(),
            next_dir: self.next_dir.opposite(),
            ..self
        }
    }
}

/// p1 の初期位置と向き(p2 はその点対称)。
pub const P1_START: (Pos, Dir) = (Pos { x: 2, y: 5 }, Dir::Right);

/// 局面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// `start` を待っている
    #[default]
    Ready,
    /// 対戦中
    Playing,
    /// 決着した
    Finished,
}

/// 受け付けなかった理由(SPEC 4 章)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Ignore {
    /// 始める前
    NotStarted,
    /// 2回目の `start`
    AlreadyStarted,
    /// 決着の後
    Finished,
    /// ダッシュを使った後の待ちの間
    Cooldown,
    /// ダッシュ中
    Dashing,
}

/// 状態全体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paint {
    /// 局面
    pub phase: Phase,
    /// 対戦が始まってからのティック数
    pub tick: u32,
    /// マス
    pub cells: Board<Cell>,
    /// 筆(p1, p2)
    pub brushes: [Brush; 2],
    /// 乱数(岩の位置だけに使う)
    pub rng: Rng,
}

impl Default for Paint {
    fn default() -> Self {
        let (at, dir) = P1_START;
        let b = Brush::new(at, dir);
        Paint {
            phase: Phase::Ready,
            tick: 0,
            cells: Board::filled(Cell::Empty),
            brushes: [b, b.mirror()],
            rng: Rng::new(0),
        }
    }
}

/// 出来事(SPEC 6 章)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// 始めた
    Started {
        /// シード
        seed: u64,
    },
    /// 次の向きを決めた(細かい出来事)
    Steered {
        /// 席
        seat: Seat,
        /// 向き
        dir: Dir,
    },
    /// ダッシュした
    Dashed {
        /// 席
        seat: Seat,
    },
    /// 塗った(細かい出来事)
    Painted {
        /// 席
        seat: Seat,
        /// マス
        at: Pos,
        /// 塗り替えた相手の色(空きなら `None`)
        from: Option<Seat>,
    },
    /// 壁・岩・止まっている相手で進めなかった(細かい出来事)
    Blocked {
        /// 席
        seat: Seat,
    },
    /// 2本がぶつかってどちらも進めなかった
    Bumped,
    /// 決着した
    Finished {
        /// p1 のマス数
        p1: u16,
        /// p2 のマス数
        p2: u16,
    },
    /// 受け付けなかった
    Ignored {
        /// 理由
        reason: Ignore,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Paint, Event>;

impl Paint {
    /// マス。
    pub fn cell(&self, p: Pos) -> Cell {
        self.cells[p]
    }

    /// 筆。
    pub fn brush(&self, seat: Seat) -> &Brush {
        &self.brushes[seat.index()]
    }

    /// 席の色のマス数。
    pub fn count(&self, seat: Seat) -> u16 {
        self.cells
            .iter()
            .filter(|&&c| c == Cell::Painted(seat))
            .count() as u16
    }

    /// 点対称に映し、席を入れ替えた状態(公平さのテスト用)。
    pub fn mirror(&self) -> Paint {
        let cells = Board::from_fn(|p: Pos| match self.cells[p.mirror()] {
            Cell::Painted(s) => Cell::Painted(s.other()),
            other => other,
        });
        Paint {
            cells,
            brushes: [self.brushes[1].mirror(), self.brushes[0].mirror()],
            ..self.clone()
        }
    }

    /// `start <seed>` の直後(R-001・R-002)。
    pub fn new(seed: u64) -> Self {
        let mut s = Paint {
            phase: Phase::Playing,
            rng: Rng::new(seed),
            ..Paint::default()
        };
        s.place_rocks();
        for seat in Seat::BOTH {
            let at = s.brush(seat).at;
            s.cells[at] = Cell::Painted(seat);
        }
        s
    }

    /// R-002 岩を置く(左半分から選び、点対称のマスにも置く)。
    fn place_rocks(&mut self) {
        let start = self.brushes[0].at;
        let near = |p: Pos| {
            p == start
                || [Dir::Up, Dir::Down, Dir::Left, Dir::Right]
                    .iter()
                    .any(|&d| start.step(d) == Some(p))
        };
        let mut candidates: Vec<Pos> = Board::<Cell>::cells::<Pos>()
            .filter(|p| p.x < W / 2 && !near(*p))
            .collect();
        for _ in 0..ROCK_PAIRS {
            let p = candidates.remove(self.rng.index(candidates.len()));
            self.cells[p] = Cell::Rock;
            self.cells[p.mirror()] = Cell::Rock;
        }
    }

    /// 遊んでいないときの理由。
    fn not_playing(&self) -> Option<Ignore> {
        match self.phase {
            Phase::Ready => Some(Ignore::NotStarted),
            Phase::Playing => None,
            Phase::Finished => Some(Ignore::Finished),
        }
    }

    /// 進める先が空いているか(盤の中で岩でない)。
    fn open(&self, p: Option<Pos>) -> Option<Pos> {
        p.filter(|&p| self.cell(p) != Cell::Rock)
    }
}

fn ignored(state: Paint, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { reason })
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// R-001 始める
    #[rule(command)]
    pub fn start(state: Paint, seed: u64) -> Outcome {
        match state.phase {
            Phase::Ready => Outcome::only_event(Paint::new(seed), Event::Started { seed }),
            Phase::Playing => ignored(state, Ignore::AlreadyStarted),
            Phase::Finished => ignored(state, Ignore::Finished),
        }
    }

    /// R-010 次の向きを決める(位置は変えない)
    #[rule(command)]
    pub fn steer(mut state: Paint, seat: Seat, dir: Dir) -> Outcome {
        if let Some(r) = state.not_playing() {
            return ignored(state, r);
        }
        state.brushes[seat.index()].next_dir = dir;
        Outcome::only_event(state, Event::Steered { seat, dir })
    }

    /// R-011 ダッシュ(位置は変えない)
    #[rule(command)]
    pub fn dash(mut state: Paint, seat: Seat) -> Outcome {
        if let Some(r) = state.not_playing() {
            return ignored(state, r);
        }
        let b = &mut state.brushes[seat.index()];
        let blocked = if b.dash > 0 {
            Some(Ignore::Dashing)
        } else if b.cooldown > 0 {
            Some(Ignore::Cooldown)
        } else {
            None
        };
        if let Some(r) = blocked {
            return ignored(state, r);
        }
        b.dash = DASH_TICKS;
        b.cooldown = DASH_COOLDOWN;
        Outcome::only_event(state, Event::Dashed { seat })
    }

    /// R-020 時間が進む
    #[rule(on_step, order = 0)]
    pub fn clock(mut state: Paint) -> Outcome {
        state.tick += 1;
        for b in &mut state.brushes {
            b.cooldown = b.cooldown.saturating_sub(1);
        }
        Outcome::unchanged(state)
    }

    /// R-030 筆が進む(同時解決: ステップの初めの状態で2本の行き先を決めてから動かす)
    #[rule(on_step, order = 10)]
    pub fn advance(mut state: Paint) -> Outcome {
        let mut events = Vec::new();
        let on_beat = state.tick.is_multiple_of(MOVE_EVERY);
        // 1・2: 進む筆と行き先(この時点の状態だけで決める)
        let mut target: [Option<Pos>; 2] = [None, None];
        let mut moving = [false; 2];
        for seat in Seat::BOTH {
            let b = &mut state.brushes[seat.index()];
            if b.dash > 0 || on_beat {
                moving[seat.index()] = true;
                b.dir = b.next_dir;
                target[seat.index()] = b.at.step(b.dir);
            }
        }
        for seat in Seat::BOTH {
            let i = seat.index();
            if !moving[i] {
                continue;
            }
            // 3: 盤の外・岩
            target[i] = state.open(target[i]);
            if target[i].is_none() {
                events.push(Event::Blocked { seat });
            }
        }
        let [a, b] = target;
        let at = [state.brushes[0].at, state.brushes[1].at];
        match (a, b) {
            // 4・5: 同じマス・入れ替わり
            (Some(ta), Some(tb)) if ta == tb || (ta == at[1] && tb == at[0]) => {
                target = [None, None];
                events.push(Event::Bumped);
            }
            _ => {
                // 6: 止まっている相手のマスへは進めない
                for seat in Seat::BOTH {
                    let (i, j) = (seat.index(), seat.other().index());
                    if target[i].is_some() && target[i] == Some(at[j]) && target[j].is_none() {
                        target[i] = None;
                        events.push(Event::Blocked { seat });
                    }
                }
            }
        }
        // 7: 動かして塗る
        for seat in Seat::BOTH {
            let i = seat.index();
            if let Some(to) = target[i] {
                state.brushes[i].at = to;
                let from = match state.cell(to) {
                    Cell::Painted(s) if s != seat => Some(s),
                    _ => None,
                };
                state.cells[to] = Cell::Painted(seat);
                events.push(Event::Painted { seat, at: to, from });
            }
            // 8
            let b = &mut state.brushes[i];
            b.dash = b.dash.saturating_sub(1);
        }
        Outcome { state, events }
    }

    /// R-040 時間切れ
    #[rule(on_step, order = 20)]
    pub fn time_up(mut state: Paint) -> Outcome {
        if state.tick < GAME_TICKS {
            return Outcome::unchanged(state);
        }
        state.phase = Phase::Finished;
        let (p1, p2) = (state.count(Seat::P1), state.count(Seat::P2));
        Outcome::only_event(state, Event::Finished { p1, p2 })
    }

    /// 対戦中だけ時間が進む
    #[rule(step_when)]
    pub fn step_when(state: &Paint) -> bool {
        state.phase == Phase::Playing
    }

    /// 進行の状態(SPEC 9 章)
    #[rule(status)]
    pub fn status(state: &Paint) -> omochabox::Status {
        match state.phase {
            Phase::Ready => omochabox::Status::awaiting(),
            Phase::Playing => omochabox::Status::Running,
            Phase::Finished => {
                let (p1, p2) = (state.count(Seat::P1), state.count(Seat::P2));
                let s = match p1.cmp(&p2) {
                    std::cmp::Ordering::Greater => {
                        omochabox::Status::finished("p1_win").ranked([["p1"], ["p2"]])
                    }
                    std::cmp::Ordering::Less => {
                        omochabox::Status::finished("p2_win").ranked([["p2"], ["p1"]])
                    }
                    std::cmp::Ordering::Equal => {
                        omochabox::Status::finished("draw").ranked([vec!["p1", "p2"]])
                    }
                };
                s.attr("p1", i64::from(p1)).attr("p2", i64::from(p2))
            }
        }
    }
}
