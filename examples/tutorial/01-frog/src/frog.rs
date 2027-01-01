//! かえるの川わたりのルール(SPEC 3〜9 章)。

pub mod data;

use omochabox::Rng;

use data::{
    lane_at, nest_at, LaneKind, FLY_EVERY, FLY_STAY, GOAL_Y, H, LANES, LIVES, NESTS, START, TIME, W,
};

/// マスの位置(x は左から 0〜12、y は下から 0〜10)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    /// 横
    pub x: u8,
    /// 縦
    pub y: u8,
}

impl Default for Pos {
    fn default() -> Self {
        Pos::START
    }
}

impl Pos {
    /// かえるが現れる位置。
    pub const START: Pos = Pos {
        x: START.0,
        y: START.1,
    };
}

/// 跳ぶ向き。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Dir {
    /// 奥(y + 1)
    #[arg(alias = "u")]
    Up,
    /// 手前(y − 1)
    #[arg(alias = "d")]
    Down,
    /// 左(x − 1)
    #[arg(alias = "l")]
    Left,
    /// 右(x + 1)
    #[arg(alias = "r")]
    Right,
}

/// 局面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// `start` を待っている
    #[default]
    Ready,
    /// 遊んでいる
    Playing,
    /// 決着した
    Finished(End),
}

/// 決着。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// 巣を全部うめた
    Clear,
    /// 残機がなくなった
    GameOver,
}

/// 死因。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Cause {
    /// 車にひかれた
    Car,
    /// 丸太のない川に落ちた
    Water,
    /// 丸太ごと盤の外へ流された
    Carried,
    /// 向こう岸の巣でないところに着いた
    Bank,
    /// うまった巣に入ろうとした
    Filled,
    /// 時間切れ
    TimeUp,
}

/// 受け付けなかった理由(SPEC 4 章)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Ignore {
    /// `start` の前に跳んだ
    NotStarted,
    /// 2回目の `start`
    AlreadyStarted,
    /// 決着の後に操作した
    Finished,
    /// 盤の外へ跳ぼうとした
    Edge,
}

/// とんぼ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fly {
    /// いる巣(0〜3)
    pub nest: u8,
    /// 残りティック(1〜40)
    pub left: u16,
}

/// 状態全体(集約)。`Default` は `start` を待つ局面(`Ready`)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crossing {
    /// 局面
    pub phase: Phase,
    /// `Playing` になってからのティック数
    pub tick: u32,
    /// 列ごとのずれ(0〜12。`LANES` の順)
    pub offsets: [u8; 8],
    /// かえるの位置
    pub frog: Pos,
    /// この命で一番進んだ行(K-01)
    pub best_y: u8,
    /// 残機
    pub lives: u8,
    /// この命の残り時間
    pub time_left: u16,
    /// うまった巣
    pub nests: [bool; 4],
    /// とんぼ
    pub dragonfly: Option<Fly>,
    /// 得点
    pub score: u32,
    /// 最後の死因(決着の属性)
    pub last_cause: Option<Cause>,
    /// 乱数
    pub rng: Rng,
}

/// 出来事(SPEC 6 章)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// 始めた
    Started {
        /// シード
        seed: u64,
    },
    /// 跳んだ
    Hopped {
        /// 着いたマス
        to: Pos,
    },
    /// 丸太ごと流された(細かい出来事)
    Carried {
        /// 流された先
        to: Pos,
    },
    /// 死んだ
    Died {
        /// 死因
        cause: Cause,
        /// 死んだマス
        at: Pos,
    },
    /// 次の命で手前の岸から始めた
    Respawned {
        /// 残機
        lives: u8,
    },
    /// 巣をうめた
    NestFilled {
        /// 巣の番号(0〜3)
        nest: u8,
        /// とんぼの得点(0 か 100)
        bonus: u32,
    },
    /// とんぼが現れた
    DragonflyAppeared {
        /// 巣の番号
        nest: u8,
    },
    /// とんぼが去った
    DragonflyLeft {
        /// 巣の番号
        nest: u8,
    },
    /// 決着した
    Finished {
        /// 結果
        result: End,
    },
    /// 受け付けなかった
    Ignored {
        /// 理由
        reason: Ignore,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Crossing, Event>;

impl Default for Crossing {
    fn default() -> Self {
        Crossing {
            phase: Phase::Ready,
            tick: 0,
            offsets: [0; 8],
            frog: Pos::START,
            best_y: 0,
            lives: LIVES,
            time_left: TIME,
            nests: [false; 4],
            dragonfly: None,
            score: 0,
            last_cause: None,
            rng: Rng::new(0),
        }
    }
}

impl Crossing {
    /// `start <seed>` の直後の状態(R-001)。列のずれを乱数から決める。
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut offsets = [0; 8];
        for o in &mut offsets {
            *o = rng.below(u64::from(W)) as u8;
        }
        Crossing {
            phase: Phase::Playing,
            offsets,
            rng,
            ..Crossing::default()
        }
    }

    /// 行 `y` の `x` のマスに車・丸太があるか(動く列でなければ偽)。
    pub fn occupied(&self, x: u8, y: u8) -> bool {
        let Some(i) = lane_at(y) else {
            return false;
        };
        let lane = &LANES[i];
        // 模様の (x − o) mod W 文字目
        let k = (usize::from(x) + usize::from(W) - usize::from(self.offsets[i])) % usize::from(W);
        lane.pattern.as_bytes()[k] == b'#'
    }

    /// うめた巣の数。
    pub fn filled(&self) -> u8 {
        self.nests.iter().filter(|&&n| n).count() as u8
    }

    /// 遊んでいるか。
    pub fn playing(&self) -> bool {
        self.phase == Phase::Playing
    }

    /// 跳ぶ先(盤の外なら `None`)。
    pub fn target(&self, dir: Dir) -> Option<Pos> {
        let Pos { x, y } = self.frog;
        let to = match dir {
            Dir::Up => Pos { x, y: y + 1 },
            Dir::Down => Pos {
                x,
                y: y.checked_sub(1)?,
            },
            Dir::Left => Pos {
                x: x.checked_sub(1)?,
                y,
            },
            Dir::Right => Pos { x: x + 1, y },
        };
        (to.x < W && to.y < H).then_some(to)
    }

    /// R-030 着地の判定。死ぬか巣をうめたら、そのイベントを足す。
    fn land(&mut self, events: &mut Vec<Event>) {
        let Pos { x, y } = self.frog;
        if let Some(i) = lane_at(y) {
            let on = self.occupied(x, y);
            match LANES[i].kind {
                LaneKind::Road if on => return self.die(Cause::Car, events),
                LaneKind::River if !on => return self.die(Cause::Water, events),
                _ => {}
            }
        }
        if y == GOAL_Y {
            match nest_at(x) {
                None => self.die(Cause::Bank, events),
                Some(n) if self.nests[n] => self.die(Cause::Filled, events),
                Some(n) => self.fill(n, events),
            }
        }
    }

    /// R-040 死ぬ。
    fn die(&mut self, cause: Cause, events: &mut Vec<Event>) {
        self.lives -= 1;
        self.last_cause = Some(cause);
        events.push(Event::Died {
            cause,
            at: self.frog,
        });
        if self.lives == 0 {
            return self.finish(End::GameOver, events);
        }
        self.next_life();
        events.push(Event::Respawned { lives: self.lives });
    }

    /// R-050 巣をうめる。
    fn fill(&mut self, nest: usize, events: &mut Vec<Event>) {
        self.nests[nest] = true;
        let bonus = match self.dragonfly {
            Some(f) if usize::from(f.nest) == nest => {
                self.dragonfly = None;
                100
            }
            _ => 0,
        };
        // K-02
        self.score += 50 + u32::from(self.time_left) / 2 + bonus;
        events.push(Event::NestFilled {
            nest: nest as u8,
            bonus,
        });
        if self.nests.iter().all(|&n| n) {
            return self.finish(End::Clear, events);
        }
        self.next_life();
    }

    /// 手前の岸から次の命を始める。
    fn next_life(&mut self) {
        self.frog = Pos::START;
        self.best_y = 0;
        self.time_left = TIME;
    }

    /// R-060 決着。
    fn finish(&mut self, result: End, events: &mut Vec<Event>) {
        if result == End::Clear {
            // K-03
            self.score += u32::from(self.lives) * 100;
        }
        self.phase = Phase::Finished(result);
        events.push(Event::Finished { result });
    }

    /// 遊んでいないときの理由。
    fn not_playing(&self) -> Option<Ignore> {
        match self.phase {
            Phase::Ready => Some(Ignore::NotStarted),
            Phase::Playing => None,
            Phase::Finished(_) => Some(Ignore::Finished),
        }
    }
}

fn ignored(state: Crossing, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { reason })
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// R-001 始める
    #[rule(command)]
    pub fn start(state: Crossing, seed: u64) -> Outcome {
        match state.phase {
            Phase::Ready => {}
            Phase::Playing => return ignored(state, Ignore::AlreadyStarted),
            Phase::Finished(_) => return ignored(state, Ignore::Finished),
        }
        Outcome::only_event(Crossing::new(seed), Event::Started { seed })
    }

    /// R-010 跳ぶ
    #[rule(command)]
    pub fn hop(mut state: Crossing, dir: Dir) -> Outcome {
        if let Some(reason) = state.not_playing() {
            return ignored(state, reason);
        }
        let Some(to) = state.target(dir) else {
            return ignored(state, Ignore::Edge);
        };
        state.frog = to;
        let mut events = vec![Event::Hopped { to }];
        if to.y > state.best_y {
            // K-01
            state.best_y = to.y;
            state.score += 10;
        }
        state.land(&mut events);
        Outcome { state, events }
    }

    /// ティックを数える
    #[rule(on_step, order = 0)]
    pub fn count(mut state: Crossing) -> Outcome {
        state.tick += 1;
        Outcome::unchanged(state)
    }

    /// R-020・R-021・R-030 列が動き、川の上のかえるが流され、着地を判定する
    #[rule(on_step, order = 10)]
    pub fn flow(mut state: Crossing) -> Outcome {
        let mut events = Vec::new();
        for (i, lane) in LANES.iter().enumerate() {
            if !state.tick.is_multiple_of(lane.period) {
                continue;
            }
            let w = i16::from(W);
            state.offsets[i] =
                (i16::from(state.offsets[i]) + i16::from(lane.dir)).rem_euclid(w) as u8;
            if lane.kind == LaneKind::River && state.frog.y == lane.y {
                let x = i16::from(state.frog.x) + i16::from(lane.dir);
                if !(0..w).contains(&x) {
                    // 盤の外へ流された(位置は盤の端のまま)
                    state.die(Cause::Carried, &mut events);
                    if !state.playing() {
                        break;
                    }
                    continue;
                }
                state.frog.x = x as u8;
                events.push(Event::Carried { to: state.frog });
            }
        }
        if state.playing() {
            state.land(&mut events);
        }
        Outcome { state, events }
    }

    /// R-035 時間が減る
    #[rule(on_step, order = 40)]
    pub fn clock(mut state: Crossing) -> Outcome {
        let mut events = Vec::new();
        state.time_left -= 1;
        if state.time_left == 0 {
            state.die(Cause::TimeUp, &mut events);
        }
        Outcome { state, events }
    }

    /// R-055 とんぼ
    #[rule(on_step, order = 50)]
    pub fn dragonfly(mut state: Crossing) -> Outcome {
        let mut events = Vec::new();
        match state.dragonfly {
            Some(mut f) => {
                f.left -= 1;
                if f.left == 0 {
                    state.dragonfly = None;
                    events.push(Event::DragonflyLeft { nest: f.nest });
                } else {
                    state.dragonfly = Some(f);
                }
            }
            None if state.tick.is_multiple_of(FLY_EVERY) => {
                let empty: Vec<u8> = (0..NESTS.len() as u8)
                    .filter(|&n| !state.nests[usize::from(n)])
                    .collect();
                let nest = empty[state.rng.index(empty.len())];
                state.dragonfly = Some(Fly {
                    nest,
                    left: FLY_STAY,
                });
                events.push(Event::DragonflyAppeared { nest });
            }
            None => {}
        }
        Outcome { state, events }
    }

    /// 遊んでいる間だけ時間が進む
    #[rule(step_when)]
    pub fn step_when(state: &Crossing) -> bool {
        state.playing()
    }

    /// 進行の状態(SPEC 9 章)
    #[rule(status)]
    pub fn status(state: &Crossing) -> omochabox::Status {
        match state.phase {
            Phase::Ready => omochabox::Status::awaiting(),
            Phase::Playing => omochabox::Status::Running,
            Phase::Finished(End::Clear) => omochabox::Status::finished("clear")
                .attr("score", i64::from(state.score))
                .attr("lives", i64::from(state.lives))
                .attr("ticks", i64::from(state.tick)),
            Phase::Finished(End::GameOver) => omochabox::Status::finished("gameover")
                .attr("score", i64::from(state.score))
                .attr("nests", i64::from(state.filled()))
                .attr(
                    "cause",
                    state.last_cause.map_or_else(String::new, |c| c.to_string()),
                ),
        }
    }
}

/// 先読みの遊び手が乱数の未来を見ないよう、状態の乱数を入れ替えられるようにする。
impl omochabox::Reseed for rules::Rules {
    fn reseed(state: &mut Crossing, seed: u64) {
        state.rng = Rng::new(seed);
    }
}
