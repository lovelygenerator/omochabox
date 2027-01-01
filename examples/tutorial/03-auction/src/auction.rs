//! 封をした入札の競りのルール(SPEC 3〜9 章)。見え方は `auction/view.rs`。

pub mod view;

use omochabox::Rng;

pub use view::{view, Role, SeatView, View};

/// 席の最大数。
pub const MAX_PLAYERS: u8 = 5;
/// 人数の最小。
pub const MIN_PLAYERS: u8 = 3;
/// 始めの所持金。
pub const START_COINS: u32 = 30;
/// 品の数(回数)。
pub const LOTS: u8 = 6;
/// 見積もりの範囲。
pub const ESTIMATE: (u8, u8) = (4, 12);
/// 値打ちのずれ(見積もり ± この値)。
pub const SPREAD: u8 = 3;

/// 席(`p1`〜`p5`)。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, omochabox::Arg)]
#[arg(prefix = "p", offset = 1, max = MAX_PLAYERS, what = "席")]
pub struct Seat(pub u8);

impl Seat {
    /// 添字。
    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    /// 人数 `players` の内の席(席の順)。
    pub fn first(players: u8) -> impl Iterator<Item = Seat> {
        (0..players).map(Seat)
    }
}

/// 品。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lot {
    /// 見積もり(全員に見える)
    pub estimate: u8,
    /// 本当の値打ち(落札した人と審判だけ)
    pub value: u8,
}

/// 局面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// `start` を待っている
    #[default]
    Ready,
    /// 入札を待っている(全員が入札していれば、次のステップで開く)
    Bidding,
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
    /// 人数が 3〜5 の外
    BadPlayers,
    /// 人数の外の席
    NoSuchSeat,
    /// この品にはもう入札した
    AlreadyBid,
    /// 所持金を超える額
    NotEnoughCoins,
}

/// 状態全体。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Auction {
    /// 局面
    pub phase: Phase,
    /// 人数(始める前は 0)
    pub players: u8,
    /// 回(1〜6。始める前は 0)
    pub round: u8,
    /// 所持金(席ごと。人数の外は 0)
    pub coins: [u32; 5],
    /// 落札した品(席ごと)
    pub won: [Vec<Lot>; 5],
    /// 今の品
    pub lot: Option<Lot>,
    /// 封をした入札(席ごと)
    pub bids: [Option<u32>; 5],
    /// 乱数(品を作るのに使う)
    pub rng: Rng,
}

/// 出来事(SPEC 6 章)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// 始めた
    Started {
        /// 人数
        players: u8,
        /// シード(審判だけに見える。ほかの役割には `None`)
        seed: Option<u64>,
    },
    /// 品を出した
    LotShown {
        /// 回
        round: u8,
        /// 見積もり
        estimate: u8,
    },
    /// 封をして入札した(ほかの役割には `amount: None` が見える)
    Bid {
        /// 席
        seat: Seat,
        /// 額
        amount: Option<u32>,
    },
    /// 落札した
    Sold {
        /// 回
        round: u8,
        /// 席
        seat: Seat,
        /// 払った額
        price: u32,
    },
    /// 落札した品の値打ちが分かった(落札した席だけに見える)
    Appraised {
        /// 席
        seat: Seat,
        /// 値打ち
        value: u8,
    },
    /// 流れた(最高額が同額か、全員が見送り)
    Unsold {
        /// 回
        round: u8,
    },
    /// 決着した
    Finished {
        /// 席ごとの合計(席の順)
        totals: Vec<(Seat, u32)>,
    },
    /// 受け付けなかった
    Ignored {
        /// 出した席(`bid` のとき)
        seat: Option<Seat>,
        /// 理由
        reason: Ignore,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Auction, Event>;

impl Auction {
    /// 人数の内の席。
    pub fn seats(&self) -> impl Iterator<Item = Seat> {
        Seat::first(self.players)
    }

    /// まだ入札していない席(席の順)。入札を待っていないときは空。
    pub fn waiting(&self) -> Vec<Seat> {
        if self.phase != Phase::Bidding {
            return Vec::new();
        }
        self.seats()
            .filter(|s| self.bids[s.index()].is_none())
            .collect()
    }

    /// 全員が入札したか(次のステップで開く)。
    pub fn all_bid(&self) -> bool {
        self.phase == Phase::Bidding && self.waiting().is_empty()
    }

    /// 合計 = 所持金 + 落札した品の値打ち(SPEC 7 章)。
    pub fn total(&self, seat: Seat) -> u32 {
        let i = seat.index();
        self.coins[i] + self.won[i].iter().map(|l| u32::from(l.value)).sum::<u32>()
    }

    /// 合計の多い順の組(同点は同じ組。組の中は席の順)。
    pub fn ranking(&self) -> Vec<Vec<Seat>> {
        let mut seats: Vec<Seat> = self.seats().collect();
        seats.sort_by_key(|&s| (std::cmp::Reverse(self.total(s)), s));
        let mut groups: Vec<Vec<Seat>> = Vec::new();
        for s in seats {
            match groups.last_mut() {
                Some(g) if self.total(g[0]) == self.total(s) => g.push(s),
                _ => groups.push(vec![s]),
            }
        }
        groups
    }

    /// R-002 品を作る。
    fn new_lot(&mut self) -> Lot {
        let (lo, hi) = ESTIMATE;
        let estimate = self.rng.range(i64::from(lo), i64::from(hi)) as u8;
        let spread = i64::from(SPREAD);
        let value = (i64::from(estimate) + self.rng.range(-spread, spread)) as u8;
        let lot = Lot { estimate, value };
        self.lot = Some(lot);
        lot
    }

    fn not_bidding(&self) -> Option<Ignore> {
        match self.phase {
            Phase::Ready => Some(Ignore::NotStarted),
            Phase::Bidding => None,
            Phase::Finished => Some(Ignore::Finished),
        }
    }
}

fn ignored(state: Auction, seat: Option<Seat>, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { seat, reason })
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// R-001 始める
    #[rule(command)]
    pub fn start(state: Auction, players: u8, seed: u64) -> Outcome {
        match state.phase {
            Phase::Ready => {}
            Phase::Bidding => return ignored(state, None, Ignore::AlreadyStarted),
            Phase::Finished => return ignored(state, None, Ignore::Finished),
        }
        if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&players) {
            return ignored(state, None, Ignore::BadPlayers);
        }
        let mut s = Auction {
            phase: Phase::Bidding,
            players,
            round: 1,
            rng: Rng::new(seed),
            ..Auction::default()
        };
        for seat in Seat::first(players) {
            s.coins[seat.index()] = START_COINS;
        }
        let lot = s.new_lot();
        Outcome {
            state: s,
            events: vec![
                Event::Started {
                    players,
                    seed: Some(seed),
                },
                Event::LotShown {
                    round: 1,
                    estimate: lot.estimate,
                },
            ],
        }
    }

    /// R-010 封をして入札する(開くのはステップ。全員が入札するまで結果は出ない)
    #[rule(command)]
    pub fn bid(mut state: Auction, seat: Seat, amount: u32) -> Outcome {
        if let Some(r) = state.not_bidding() {
            return ignored(state, Some(seat), r);
        }
        let i = seat.index();
        let reason = if seat.0 >= state.players {
            Some(Ignore::NoSuchSeat)
        } else if state.bids[i].is_some() {
            Some(Ignore::AlreadyBid)
        } else if amount > state.coins[i] {
            Some(Ignore::NotEnoughCoins)
        } else {
            None
        };
        if let Some(r) = reason {
            return ignored(state, Some(seat), r);
        }
        state.bids[i] = Some(amount);
        Outcome::only_event(
            state,
            Event::Bid {
                seat,
                amount: Some(amount),
            },
        )
    }

    /// R-020 開く(・R-030 決着)。`step_when` が「全員が入札した」ときだけ呼ぶ
    #[rule(on_step, order = 10)]
    pub fn open(mut state: Auction) -> Outcome {
        let lot = state.lot.expect("入札を待っている間は品がある");
        let round = state.round;
        let mut events = Vec::new();
        // 1: いちばん高い額を出したのが1人だけなら落札。同額か全員 0 なら流れる
        let top = state.seats().filter_map(|s| state.bids[s.index()]).max();
        let leaders: Vec<Seat> = state
            .seats()
            .filter(|s| top.is_some_and(|t| t > 0 && state.bids[s.index()] == Some(t)))
            .collect();
        match (top, leaders.as_slice()) {
            (Some(price), [seat]) => {
                let i = seat.index();
                state.coins[i] -= price;
                state.won[i].push(lot);
                events.push(Event::Sold {
                    round,
                    seat: *seat,
                    price,
                });
                events.push(Event::Appraised {
                    seat: *seat,
                    value: lot.value,
                });
            }
            _ => events.push(Event::Unsold { round }),
        }
        // 2
        state.bids = [None; 5];
        state.lot = None;
        // 3: 次の品か決着
        if state.round == LOTS {
            state.phase = Phase::Finished;
            let totals = state.seats().map(|s| (s, state.total(s))).collect();
            events.push(Event::Finished { totals });
        } else {
            state.round += 1;
            let lot = state.new_lot();
            events.push(Event::LotShown {
                round: state.round,
                estimate: lot.estimate,
            });
        }
        Outcome { state, events }
    }

    /// 全員が入札したときだけステップが進む(入札していない人がいれば待つ)
    #[rule(step_when)]
    pub fn step_when(state: &Auction) -> bool {
        state.all_bid()
    }

    /// 時計は品の番号(ログの見出しになる)
    #[rule(clock)]
    pub fn clock(state: &Auction) -> Option<u64> {
        Some(u64::from(state.round))
    }

    /// 進行の状態(SPEC 9 章)。待っているのは、まだ入札していない全員
    #[rule(status)]
    pub fn status(state: &Auction) -> omochabox::Status {
        match state.phase {
            Phase::Ready => omochabox::Status::awaiting(),
            Phase::Bidding if state.all_bid() => omochabox::Status::Running,
            Phase::Bidding => {
                omochabox::Status::awaiting_from(state.waiting().iter().map(Seat::to_string))
            }
            Phase::Finished => {
                let ranking: Vec<Vec<String>> = state
                    .ranking()
                    .iter()
                    .map(|g| g.iter().map(Seat::to_string).collect())
                    .collect();
                state
                    .seats()
                    .fold(omochabox::Status::finished("finished"), |st, s| {
                        st.attr(s.to_string(), i64::from(state.total(s)))
                    })
                    .ranked(ranking)
            }
        }
    }
}

/// 次の品は乱数の未来にある。先読みの遊び手が見ないよう、差し替えられるようにする。
impl omochabox::Reseed for rules::Rules {
    fn reseed(state: &mut Auction, seed: u64) {
        state.rng = Rng::new(seed);
    }
}

/// 誰に何が見えるか(SPEC 6 章)。`_` なしの match で、イベントを足すとここがコンパイルエラーになる。
///
/// - シード(`start` の行と `Started`)は審判だけ。品の値打ちが分かるため
/// - 入札額はその席だけ。ほかの役割には `amount: None`(「入札した」ことだけ)が見え、開いた後も明かさない
/// - 品の値打ち(`Appraised`)は落札した席だけ(`Only`)
/// - 席のコマンドの `Ignored` はその席だけ(`NotEnoughCoins` は所持金と比べた額の手がかりになる)
/// - `bid` の行は、引数の額を伏せられないので、行ごとその席だけ
impl omochabox::Visibility for rules::Rules {
    type Role = Role;

    /// 観戦者と、人数の内の席(人数で変わる。始める前は観戦者だけ)
    fn roles(state: &Auction) -> Vec<Role> {
        std::iter::once(Role::Spectator)
            .chain(state.seats().map(Role::Seat))
            .collect()
    }

    fn event_scope(event: &Event) -> omochabox::Scope<Role, Event> {
        use omochabox::Scope;
        match event {
            Event::Started { players, .. } => Scope::Redacted {
                full: Vec::new(),
                others: Event::Started {
                    players: *players,
                    seed: None,
                },
            },
            Event::Bid { seat, .. } => Scope::Redacted {
                full: vec![Role::Seat(*seat)],
                others: Event::Bid {
                    seat: *seat,
                    amount: None,
                },
            },
            Event::Appraised { seat, .. }
            | Event::Ignored {
                seat: Some(seat), ..
            } => Scope::Only(vec![Role::Seat(*seat)]),
            Event::Ignored { seat: None, .. }
            | Event::LotShown { .. }
            | Event::Sold { .. }
            | Event::Unsold { .. }
            | Event::Finished { .. } => Scope::All,
        }
    }

    fn command_scope(command: &rules::Command) -> omochabox::Scope<Role, rules::Command> {
        match command {
            rules::Command::Bid { seat, .. } => omochabox::Scope::Only(vec![Role::Seat(*seat)]),
            // シードを含むので審判だけ
            rules::Command::Start { .. } => omochabox::Scope::Only(Vec::new()),
        }
    }
}
