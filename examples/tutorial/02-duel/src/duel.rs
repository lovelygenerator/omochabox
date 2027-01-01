//! 伏せて出す数字の勝負のルール(SPEC 3〜9 章)。見え方は `duel/view.rs`。

pub mod view;

use std::fmt;
use std::str::FromStr;

use omochabox::Rng;

pub use view::{view, Played, Role, SeatView, View};

/// 札の最大(札は 1〜8)。
pub const MAX_CARD: u8 = 8;
/// 回数。
pub const ROUNDS: u8 = 8;
/// 賞品の合計(1〜8 の和)。
pub const TOTAL: u8 = 36;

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

/// 札(1〜8)。台本では数だけを書く(`play p1 5`)。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Card(u8);

impl Card {
    /// 数から札を作る(範囲の外なら `None`)。
    pub fn new(n: u8) -> Option<Card> {
        (1..=MAX_CARD).contains(&n).then_some(Card(n))
    }

    /// 数。
    pub fn value(self) -> u8 {
        self.0
    }

    /// 1〜8 の札(小さい順)。
    pub fn all() -> impl Iterator<Item = Card> {
        (1..=MAX_CARD).map(Card)
    }
}

/// 数だけの番号は `derive(Arg)` の接頭辞で書けないので、`Display` と `FromStr` を手で書く。
impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for Card {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<u8>()
            .ok()
            .and_then(Card::new)
            .ok_or_else(|| format!("札は 1〜{MAX_CARD} です: {s}"))
    }
}

/// 札の集合(ビット集合。手札と残りの賞品に使う)。
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Hand(u16);

impl Hand {
    /// 1〜8 の全部。
    pub fn full() -> Hand {
        Card::all().fold(Hand::default(), |h, c| h.with(c))
    }

    /// 持っているか。
    pub fn has(self, c: Card) -> bool {
        self.0 & (1 << c.0) != 0
    }

    /// 足した集合。
    pub fn with(self, c: Card) -> Hand {
        Hand(self.0 | (1 << c.0))
    }

    /// 除いた集合。
    pub fn without(self, c: Card) -> Hand {
        Hand(self.0 & !(1 << c.0))
    }

    /// 枚数。
    pub fn len(self) -> u8 {
        self.0.count_ones() as u8
    }

    /// 空か。
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// 数の合計。
    pub fn sum(self) -> u8 {
        self.cards().map(Card::value).sum()
    }

    /// 札(小さい順)。
    pub fn cards(self) -> impl Iterator<Item = Card> {
        Card::all().filter(move |&c| self.has(c))
    }
}

/// 局面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// `start` を待っている
    #[default]
    Ready,
    /// 札を待っている(2人とも出していれば、次のステップで開く)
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
    /// この回はもう出した
    AlreadyPlayed,
    /// 手札にない札
    NotInHand,
}

/// 状態全体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Duel {
    /// 局面
    pub phase: Phase,
    /// 回(1〜8。始める前は 0)
    pub round: u8,
    /// 手札(p1, p2)
    pub hands: [Hand; 2],
    /// 伏せて出した札(p1, p2)
    pub played: [Option<Card>; 2],
    /// まだめくっていない賞品(順は乱数の未来にあるので、状態には集合だけを持つ)
    pub prizes: Hand,
    /// 今の賞品
    pub prize: Option<Card>,
    /// 持ち越しの合計
    pub carry: u8,
    /// 得点(p1, p2)
    pub scores: [u8; 2],
    /// 乱数(賞品をめくるのに使う)
    pub rng: Rng,
}

impl Default for Duel {
    fn default() -> Self {
        Duel {
            phase: Phase::Ready,
            round: 0,
            hands: [Hand::default(); 2],
            played: [None; 2],
            prizes: Hand::default(),
            prize: None,
            carry: 0,
            scores: [0; 2],
            rng: Rng::new(0),
        }
    }
}

/// 出来事(SPEC 6 章)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// 始めた
    Started {
        /// シード(審判だけに見える。ほかの役割には `None`)
        seed: Option<u64>,
    },
    /// 賞品をめくった
    PrizeShown {
        /// 回
        round: u8,
        /// 賞品
        prize: Card,
        /// 持ち越し
        carry: u8,
    },
    /// 伏せて出した(相手と観戦者には `card: None` が見える)
    Played {
        /// 席
        seat: Seat,
        /// 札
        card: Option<Card>,
    },
    /// 2人の札を開いた
    Revealed {
        /// p1 の札
        p1: Card,
        /// p2 の札
        p2: Card,
    },
    /// 賞品を取った
    Won {
        /// 席
        seat: Seat,
        /// 得た点(賞品 + 持ち越し)
        points: u8,
    },
    /// 同じ数で、賞品を持ち越した
    Tied {
        /// 持ち越しの合計
        carry: u8,
    },
    /// 決着した
    Finished {
        /// p1 の得点
        p1: u8,
        /// p2 の得点
        p2: u8,
    },
    /// 受け付けなかった
    Ignored {
        /// 出した席(`play` のとき)
        seat: Option<Seat>,
        /// 理由
        reason: Ignore,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Duel, Event>;

impl Duel {
    /// まだ出していない席(席の順)。札を待っていないときは空。
    pub fn waiting(&self) -> Vec<Seat> {
        if self.phase != Phase::Bidding {
            return Vec::new();
        }
        Seat::BOTH
            .into_iter()
            .filter(|s| self.played[s.index()].is_none())
            .collect()
    }

    /// 2人とも出したか(次のステップで開く)。
    pub fn both_played(&self) -> bool {
        self.phase == Phase::Bidding && self.played.iter().all(Option::is_some)
    }

    /// 残りの賞品から1枚めくる(R-001・R-020)。
    fn draw_prize(&mut self) -> Card {
        let cards: Vec<Card> = self.prizes.cards().collect();
        let card = cards[self.rng.index(cards.len())];
        self.prizes = self.prizes.without(card);
        self.prize = Some(card);
        card
    }

    fn not_bidding(&self) -> Option<Ignore> {
        match self.phase {
            Phase::Ready => Some(Ignore::NotStarted),
            Phase::Bidding => None,
            Phase::Finished => Some(Ignore::Finished),
        }
    }
}

fn ignored(state: Duel, seat: Option<Seat>, reason: Ignore) -> Outcome {
    Outcome::only_event(state, Event::Ignored { seat, reason })
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// R-001 始める
    #[rule(command)]
    pub fn start(state: Duel, seed: u64) -> Outcome {
        match state.phase {
            Phase::Ready => {}
            Phase::Bidding => return ignored(state, None, Ignore::AlreadyStarted),
            Phase::Finished => return ignored(state, None, Ignore::Finished),
        }
        let mut s = Duel {
            phase: Phase::Bidding,
            round: 1,
            hands: [Hand::full(); 2],
            prizes: Hand::full(),
            rng: Rng::new(seed),
            ..Duel::default()
        };
        let prize = s.draw_prize();
        Outcome {
            state: s,
            events: vec![
                Event::Started { seed: Some(seed) },
                Event::PrizeShown {
                    round: 1,
                    prize,
                    carry: 0,
                },
            ],
        }
    }

    /// R-010 伏せて出す(開くのはステップ。2人とも出すまで結果は出ない)
    #[rule(command)]
    pub fn play(mut state: Duel, seat: Seat, card: Card) -> Outcome {
        if let Some(r) = state.not_bidding() {
            return ignored(state, Some(seat), r);
        }
        let i = seat.index();
        if state.played[i].is_some() {
            return ignored(state, Some(seat), Ignore::AlreadyPlayed);
        }
        if !state.hands[i].has(card) {
            return ignored(state, Some(seat), Ignore::NotInHand);
        }
        state.hands[i] = state.hands[i].without(card);
        state.played[i] = Some(card);
        Outcome::only_event(
            state,
            Event::Played {
                seat,
                card: Some(card),
            },
        )
    }

    /// R-020 開く(・R-030 決着)。`step_when` が「2人とも出した」ときだけ呼ぶ
    #[rule(on_step, order = 10)]
    pub fn reveal(mut state: Duel) -> Outcome {
        let [Some(a), Some(b)] = state.played else {
            unreachable!("step_when が2人とも出したときだけ呼ぶ")
        };
        let prize = state.prize.expect("札を待っている間は賞品がある");
        let mut events = vec![Event::Revealed { p1: a, p2: b }];
        // 2: 大きいほうが取る。同じなら持ち越す
        match a.cmp(&b) {
            std::cmp::Ordering::Equal => {
                state.carry += prize.value();
                events.push(Event::Tied { carry: state.carry });
            }
            order => {
                let seat = if order.is_gt() { Seat::P1 } else { Seat::P2 };
                let points = prize.value() + state.carry;
                state.scores[seat.index()] += points;
                state.carry = 0;
                events.push(Event::Won { seat, points });
            }
        }
        // 3
        state.played = [None; 2];
        state.prize = None;
        // 4: 次の回か決着
        if state.round == ROUNDS {
            state.phase = Phase::Finished;
            let [p1, p2] = state.scores;
            events.push(Event::Finished { p1, p2 });
        } else {
            state.round += 1;
            let prize = state.draw_prize();
            events.push(Event::PrizeShown {
                round: state.round,
                prize,
                carry: state.carry,
            });
        }
        Outcome { state, events }
    }

    /// 2人とも出したときだけステップが進む(1人目の後の `step` は相手を待つ)
    #[rule(step_when)]
    pub fn step_when(state: &Duel) -> bool {
        state.both_played()
    }

    /// 時計は回の番号(ログの見出しになる)
    #[rule(clock)]
    pub fn clock(state: &Duel) -> Option<u64> {
        Some(u64::from(state.round))
    }

    /// 進行の状態(SPEC 9 章)。待っているのは、まだ出していない席だけ
    #[rule(status)]
    pub fn status(state: &Duel) -> omochabox::Status {
        match state.phase {
            Phase::Ready => omochabox::Status::awaiting(),
            Phase::Bidding if state.both_played() => omochabox::Status::Running,
            Phase::Bidding => {
                omochabox::Status::awaiting_from(state.waiting().iter().map(Seat::to_string))
            }
            Phase::Finished => {
                let [p1, p2] = state.scores;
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

/// 次にめくる賞品は乱数の未来にある。先読みの遊び手が見ないよう、差し替えられるようにする。
impl omochabox::Reseed for rules::Rules {
    fn reseed(state: &mut Duel, seed: u64) {
        state.rng = Rng::new(seed);
    }
}

/// 誰に何が見えるか(SPEC 6 章)。`_` なしの match で、イベントを足すとここがコンパイルエラーになる。
///
/// - シード(`start` の行と `Started`)は審判だけ。賞品をめくる順が分かるため
/// - 出した札はその席だけ。ほかの役割には `card: None`(「出した」ことだけ)が見える
/// - 席のコマンドの `Ignored` はその席だけ(`NotInHand` は手札の推測材料になるため)
/// - `play` の行は、引数の札を伏せられないので、行ごとその席だけ
impl omochabox::Visibility for rules::Rules {
    type Role = Role;

    fn roles(_: &Duel) -> Vec<Role> {
        vec![Role::Spectator, Role::Seat(Seat::P1), Role::Seat(Seat::P2)]
    }

    fn event_scope(event: &Event) -> omochabox::Scope<Role, Event> {
        use omochabox::Scope;
        match event {
            Event::Played { seat, .. } => Scope::Redacted {
                full: vec![Role::Seat(*seat)],
                others: Event::Played {
                    seat: *seat,
                    card: None,
                },
            },
            Event::Ignored {
                seat: Some(seat), ..
            } => Scope::Only(vec![Role::Seat(*seat)]),
            // シードからは賞品をめくる順が分かるので、審判だけ
            Event::Started { .. } => Scope::Redacted {
                full: Vec::new(),
                others: Event::Started { seed: None },
            },
            Event::Ignored { seat: None, .. }
            | Event::PrizeShown { .. }
            | Event::Revealed { .. }
            | Event::Won { .. }
            | Event::Tied { .. }
            | Event::Finished { .. } => Scope::All,
        }
    }

    fn command_scope(command: &rules::Command) -> omochabox::Scope<Role, rules::Command> {
        match command {
            rules::Command::Play { seat, .. } => omochabox::Scope::Only(vec![Role::Seat(*seat)]),
            // シードを含むので審判だけ
            rules::Command::Start { .. } => omochabox::Scope::Only(Vec::new()),
        }
    }
}

/// 役割から見た状態(`view`)と、役割が出してよいコマンド。役割ごとの遊び手(`testing::Seats`)と、
/// 見え方だけを送る通信(`net::Host`)が使う。
///
/// - 席は自分の席の `play` だけを出せる
/// - `start`(シードを含む)はどの役割も出せない(ホストが出す)
impl omochabox::Observe for rules::Rules {
    type View = View;

    fn view(state: &Duel, role: Option<&Role>) -> View {
        view(state, role.copied())
    }

    fn may_issue(command: &rules::Command, role: &Role) -> bool {
        match command {
            rules::Command::Play { seat, .. } => *role == Role::Seat(*seat),
            rules::Command::Start { .. } => false,
        }
    }
}
