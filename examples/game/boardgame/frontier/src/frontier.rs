//! frontier のドメイン: 卓(`Game`)・イベント・ルール(SPEC 3〜9 章)。
//!
//! 隠れ情報(手札の種類・計画カード・山札の並び)は状態にそのまま持つ。見る人ごとの見え方は
//! `view` モジュールの純粋関数で作る(R-096)。受理の検査(`check`)は卓と見え方の両方に使う(R-097)。

use std::fmt;
use std::str::FromStr;

use omochabox::{Arg, Rng};

pub mod board;
pub mod bundle;
pub mod check;
pub mod view;

pub use board::{
    edge_between, geometry, Board, EdgeId, HexId, Market, Terrain, VertexId, EDGES, HEXES, VERTICES,
};
pub use bundle::{Bundle, Resource};
pub use check::Visible;
pub use view::{choices, standings, view, waiting_for, Role, SeatSummary, Standings, View};

/// 席の最大数。
pub const MAX_PLAYERS: usize = 4;
/// 1 人の駒: 街道。
pub const TRAIL_PIECES: usize = 14;
/// 1 人の駒: 野営地。
pub const CAMP_PIECES: usize = 5;
/// 1 人の駒: 宿場町。
pub const TOWN_PIECES: usize = 4;
/// 銀行の各資源の最初の枚数。
pub const BANK_EACH: u8 = 20;
/// 計画カードの枚数。
pub const DECK_SIZE: usize = 23;
/// 1 手番の申し出の上限(R-063)。
pub const MAX_OFFERS: u8 = 3;
/// 隊商路の条件(街道の長さ)。
pub const ROUTE_MIN: u8 = 5;
/// 守備隊の条件(衛兵の数)。
pub const GARRISON_MIN: u8 = 3;
/// 手番の上限の最大。
pub const MAX_TURNS_LIMIT: u32 = 10_000;

// ---------------------------------------------------------------------------
// 席
// ---------------------------------------------------------------------------

/// 席 `p1`〜`p4`(添字 0〜3)。手番は p1 → p2 → … の順に回る。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, omochabox::Arg)]
#[arg(what = "席")]
pub enum Seat {
    /// 1 番目の席
    P1,
    /// 2 番目の席
    P2,
    /// 3 番目の席
    P3,
    /// 4 番目の席
    P4,
}

impl Seat {
    /// 添字(0 始まり)。
    pub fn index(self) -> usize {
        self as usize
    }

    /// 添字から作る。
    pub fn from_index(index: usize) -> Seat {
        Seat::ALL[index]
    }
}

/// 席の集合(ビット集合。1 バイト)。
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct SeatSet(pub u8);

impl SeatSet {
    /// 空の集合。
    pub const EMPTY: SeatSet = SeatSet(0);

    /// 席を足した集合。
    pub fn with(self, seat: Seat) -> SeatSet {
        SeatSet(self.0 | (1 << seat.index()))
    }

    /// 席を除いた集合。
    pub fn without(self, seat: Seat) -> SeatSet {
        SeatSet(self.0 & !(1 << seat.index()))
    }

    /// 席を含むか。
    pub fn contains(self, seat: Seat) -> bool {
        self.0 & (1 << seat.index()) != 0
    }

    /// 空か。
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// 席の昇順の並び。
    pub fn seats(self) -> Vec<Seat> {
        Seat::ALL
            .iter()
            .copied()
            .filter(|s| self.contains(*s))
            .collect()
    }
}

impl fmt::Debug for SeatSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<String> = self.seats().iter().map(|s| s.to_string()).collect();
        write!(f, "{{{}}}", names.join(","))
    }
}

/// 奪う相手: 席か `none`。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Victim {
    /// 奪わない(奪える相手がいないとき)
    Nobody,
    /// その席から奪う
    Seat(Seat),
}

impl fmt::Display for Victim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Victim::Nobody => f.write_str("none"),
            Victim::Seat(s) => write!(f, "{s}"),
        }
    }
}

impl FromStr for Victim {
    type Err = omochabox::ParseKeyError;

    fn from_str(s: &str) -> Result<Victim, Self::Err> {
        if s == "none" {
            return Ok(Victim::Nobody);
        }
        s.parse::<Seat>()
            .map(Victim::Seat)
            .map_err(|_| omochabox::ParseKeyError {
                what: "奪う相手(席か none)",
                input: s.to_string(),
            })
    }
}

// ---------------------------------------------------------------------------
// 設定・計画カード
// ---------------------------------------------------------------------------

/// 盤の作り方。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "盤の作り方")]
pub enum Layout {
    /// 10 章の決まった盤
    Fixed,
    /// シードから作る盤(K-41)
    Random,
}

/// 卓の設定(`setup` コマンドで変える)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Config {
    /// 人数(2〜4)
    pub players: u8,
    /// 乱数のシード(0 も可)
    pub seed: u64,
    /// 盤の作り方
    pub layout: Layout,
    /// 目標点(3〜20)
    pub target: u8,
    /// 手番の上限(0 = 上限なし。最大 10,000)
    pub max_turns: u32,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            players: 4,
            seed: 1,
            layout: Layout::Fixed,
            target: 10,
            max_turns: 0,
        }
    }
}

impl Config {
    /// 3 章の範囲に収まっているか。
    pub fn is_valid(&self) -> bool {
        (2..=MAX_PLAYERS as u8).contains(&self.players)
            && (3..=20).contains(&self.target)
            && self.max_turns <= MAX_TURNS_LIMIT
    }
}

/// 計画カードの種類。宣言の順が「種類の順」。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, omochabox::Arg)]
#[arg(what = "計画カード")]
pub enum PlanKind {
    /// 衛兵
    Guard,
    /// 敷石
    Paving,
    /// 豊作
    Plenty,
    /// 買い占め
    Hoard,
    /// 記念碑(得点のカード)
    Monument,
}

impl PlanKind {
    /// 山札の中の枚数(10 章)。
    pub fn count(self) -> usize {
        match self {
            PlanKind::Guard => 12,
            PlanKind::Paving | PlanKind::Plenty | PlanKind::Hoard => 2,
            PlanKind::Monument => 5,
        }
    }
}

/// 山札の並び(シャッフルの前。K-42)。
pub fn unshuffled_deck() -> Vec<PlanKind> {
    let mut deck = Vec::with_capacity(DECK_SIZE);
    for k in PlanKind::ALL {
        for _ in 0..k.count() {
            deck.push(*k);
        }
    }
    deck
}

// ---------------------------------------------------------------------------
// 状態
// ---------------------------------------------------------------------------

/// 建物の種類。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuildingKind {
    /// 野営地(1 点、生産 1)
    Camp,
    /// 宿場町(2 点、生産 2)
    Town,
}

/// 建物: 持ち主と種類。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Building {
    /// 持ち主
    pub owner: Seat,
    /// 種類
    pub kind: BuildingKind,
}

/// 席ごとの状態。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SeatState {
    /// 手札(資源)
    pub hand: Bundle,
    /// 使える計画カード(記念碑を含む)。種類の順
    pub ready: Vec<PlanKind>,
    /// この手番に買った計画カード。種類の順
    pub fresh: Vec<PlanKind>,
    /// 使った衛兵の数
    pub guards: u8,
}

/// 申し出への答え。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    /// まだ答えていない
    Pending,
    /// 受けた
    Accepted,
    /// 断った(人数の外と手番の席もこれ扱い)
    Rejected,
}

/// 申し出: 手番の席が出す交易の条件と、他の席の答え。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Offer {
    /// 申し出た席(手番の席)
    pub from: Seat,
    /// 渡す組
    pub give: Bundle,
    /// 受け取る組
    pub get: Bundle,
    /// 席ごとの答え
    pub answers: [Answer; MAX_PLAYERS],
}

/// 割り込みの局面から戻る先。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resume {
    /// サイコロの前
    BeforeRoll,
    /// サイコロの後
    Main,
}

impl Resume {
    fn phase(self) -> Phase {
        match self {
            Resume::BeforeRoll => Phase::BeforeRoll,
            Resume::Main => Phase::Main,
        }
    }
}

/// 局面(1.2 の流れ)。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Phase {
    /// 初期配置。`index` は 0..2N、`camped` は置いたばかりの野営地
    Setup {
        /// 何番目の配置か
        index: u8,
        /// 置いたばかりの野営地(街道を待つ)
        camped: Option<VertexId>,
    },
    /// サイコロの前
    BeforeRoll,
    /// 7 の捨て札を待つ
    Discard {
        /// まだ捨てていない席
        pending: SeatSet,
        /// 席ごとに捨てる枚数(捨てた席は 0)
        owed: [u8; MAX_PLAYERS],
    },
    /// 砂嵐を動かす
    Storm {
        /// 動かした後に戻る局面
        resume: Resume,
    },
    /// サイコロの後(建設・交易・手番の終わり)
    Main,
    /// 申し出への答えを待つ
    Trade {
        /// 申し出
        offer: Offer,
    },
    /// 敷石で街道を置く
    FreeTrails {
        /// 残りの本数(1〜2)
        left: u8,
        /// 置いた本数(SPEC の外。`FreeTrailsEnded::placed` を出すため)
        placed: u8,
        /// 置き終えた後に戻る局面
        resume: Resume,
    },
    /// 決着
    Over {
        /// 結果のラベル(`p2_win` / `timeout`)
        result: String,
    },
}

/// 称号。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Title {
    /// 隊商路
    TradeRoute,
    /// 守備隊
    Garrison,
}

/// 申し出が閉じた理由。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CloseReason {
    /// 手番の席が取り下げた
    Withdrawn,
    /// 全員が断った
    AllRejected,
}

impl fmt::Display for CloseReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CloseReason::Withdrawn => "withdrawn",
            CloseReason::AllRejected => "all_rejected",
        })
    }
}

/// 卓: 集約。盤・建物・街道・各席・銀行・計画カードの山札・砂嵐・局面・乱数。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Game {
    /// 設定
    pub config: Config,
    /// 盤(作った後は変わらない)
    pub board: Board,
    /// 局面
    pub phase: Phase,
    /// 手番の席(初期配置の間は置き順の席)
    pub current: Seat,
    /// 通常の手番の通し番号(初期配置の間は 0)
    pub turn: u32,
    /// この手番に計画カードを使ったか
    pub plan_played: bool,
    /// この手番の申し出の回数
    pub offers: u8,
    /// 頂点ごとの建物
    pub vertices: [Option<Building>; VERTICES],
    /// 辺ごとの街道の持ち主
    pub edges: [Option<Seat>; EDGES],
    /// 各席(人数分)
    pub seats: Vec<SeatState>,
    /// 銀行の資源の残り
    pub bank: Bundle,
    /// 計画カードの山札(先頭から引く)
    pub deck: Vec<PlanKind>,
    /// 使って捨てた計画カード(衛兵を除く。SPEC の外。I-02 の保存を確かめるため)
    pub spent: Vec<PlanKind>,
    /// 砂嵐のいるタイル
    pub storm: HexId,
    /// 隊商路の持ち主
    pub route: Option<Seat>,
    /// 守備隊の持ち主
    pub garrison: Option<Seat>,
    /// 仕込み: 次の roll の目
    pub rigged: Option<(u8, u8)>,
    /// 進行用の乱数(K-40)
    pub rng: Rng,
}

impl Default for Game {
    fn default() -> Game {
        Game::new(Config::default())
    }
}

impl Game {
    /// 設定から卓を作る(R-010 の手順)。
    pub fn new(config: Config) -> Game {
        let board = match config.layout {
            Layout::Fixed => Board::fixed(),
            Layout::Random => Board::random(config.seed),
        };
        let mut rng = Rng::new(config.seed);
        let mut deck = unshuffled_deck();
        rng.shuffle(&mut deck);
        let storm = board.dunes();
        Game {
            config,
            board,
            phase: Phase::Setup {
                index: 0,
                camped: None,
            },
            current: Seat::P1,
            turn: 0,
            plan_played: false,
            offers: 0,
            vertices: [None; VERTICES],
            edges: [None; EDGES],
            seats: vec![SeatState::default(); config.players as usize],
            bank: Bundle::each(BANK_EACH),
            deck,
            spent: Vec::new(),
            storm,
            route: None,
            garrison: None,
            rigged: None,
            rng,
        }
    }

    /// 人数。
    pub fn players(&self) -> usize {
        self.seats.len()
    }

    /// 席の状態。
    pub fn seat(&self, seat: Seat) -> &SeatState {
        &self.seats[seat.index()]
    }

    fn seat_mut(&mut self, seat: Seat) -> &mut SeatState {
        &mut self.seats[seat.index()]
    }

    /// 記念碑の数(ready と fresh)。
    pub fn monuments(&self, seat: Seat) -> u8 {
        let s = self.seat(seat);
        s.ready
            .iter()
            .chain(s.fresh.iter())
            .filter(|k| **k == PlanKind::Monument)
            .count() as u8
    }

    /// 得点(K-20。記念碑を含む)。
    pub fn vp(&self, seat: Seat) -> u8 {
        check::public_vp(self, seat) + self.monuments(seat)
    }

    /// 街道の長さ(K-30)。
    pub fn trail_length(&self, seat: Seat) -> u8 {
        check::trail_length(&self.vertices, &self.edges, seat)
    }
}

// ---------------------------------------------------------------------------
// イベント
// ---------------------------------------------------------------------------

/// 無効なコマンドの理由(4 章の表の順に判定する)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ignore {
    /// 決着の後
    GameOver,
    /// その席はない(人数の外)
    NoSuchSeat,
    /// `setup`: 何か置いた後
    AlreadyStarted,
    /// `setup`: 設定が範囲の外
    BadSetup,
    /// その局面では受け付けない
    WrongPhase,
    /// 手番(置き順)の席でない
    NotYourTurn,
    /// 捨てる必要がない・もう答えた
    NotWaiting,
    /// 番号が範囲の外
    NoSuchPlace,
    /// もう建物・街道がある
    Occupied,
    /// 距離の規則
    TooClose,
    /// つながっていない
    NotConnected,
    /// 自分の野営地でない
    NotYourCamp,
    /// 手元の駒がない
    NoPieces,
    /// 資源が足りない
    NotEnough,
    /// 山札が空
    DeckEmpty,
    /// 使えるその計画カードがない
    NoCard,
    /// この手番にもう計画カードを使った
    AlreadyPlayed,
    /// 枚数が違う
    WrongCount,
    /// 銀行に足りない
    BankEmpty,
    /// 砂嵐を同じタイルに置こうとした
    SameHex,
    /// 奪う相手の誤り
    BadVictim,
    /// 交易の条件の誤り
    BadTrade,
    /// 申し出の上限
    TooManyOffers,
    /// 相手が受けていない
    NotAccepted,
    /// 仕込みの目が 1〜6 の外
    BadDice,
}

impl Ignore {
    /// 全ての理由(表の順)。
    pub const ALL: [Ignore; 25] = [
        Ignore::GameOver,
        Ignore::NoSuchSeat,
        Ignore::AlreadyStarted,
        Ignore::BadSetup,
        Ignore::WrongPhase,
        Ignore::NotYourTurn,
        Ignore::NotWaiting,
        Ignore::NoSuchPlace,
        Ignore::Occupied,
        Ignore::TooClose,
        Ignore::NotConnected,
        Ignore::NotYourCamp,
        Ignore::NoPieces,
        Ignore::NotEnough,
        Ignore::DeckEmpty,
        Ignore::NoCard,
        Ignore::AlreadyPlayed,
        Ignore::WrongCount,
        Ignore::BankEmpty,
        Ignore::SameHex,
        Ignore::BadVictim,
        Ignore::BadTrade,
        Ignore::TooManyOffers,
        Ignore::NotAccepted,
        Ignore::BadDice,
    ];
}

/// ドメインイベント(6 章。名前は安定した識別子)。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// 卓を設定した(R-010)
    Configured {
        /// 人数
        players: u8,
        /// シード。審判だけに見える(ほかの役割には `None`。ルールは `Some` で出す)
        seed: Option<u64>,
        /// 盤の作り方
        layout: Layout,
        /// 目標点
        target: u8,
        /// 手番の上限
        max_turns: u32,
    },
    /// 野営地を置いた(R-020 / R-050)
    Camped {
        /// 席
        seat: Seat,
        /// 頂点
        at: VertexId,
    },
    /// 最初の資源(R-020)
    StartingResources {
        /// 席
        seat: Seat,
        /// 受け取った組
        cards: Bundle,
    },
    /// 街道を置いた(R-021 / R-051 / R-073)
    TrailBuilt {
        /// 席
        seat: Seat,
        /// 辺
        at: EdgeId,
        /// 費用なしか
        free: bool,
    },
    /// 初期配置を終えた(R-021)
    SetupEnded,
    /// 手番を始めた(R-081)
    TurnStarted {
        /// 手番の通し番号
        turn: u32,
        /// 手番の席
        seat: Seat,
    },
    /// サイコロ(R-030)
    Rolled {
        /// 席
        seat: Seat,
        /// 1 つ目の目
        a: u8,
        /// 2 つ目の目
        b: u8,
        /// 合計
        sum: u8,
    },
    /// 生産(R-032)
    Produced {
        /// 席
        seat: Seat,
        /// 受け取った組
        cards: Bundle,
    },
    /// 銀行が足りず配らなかった(R-032 / K-03)
    Shortage {
        /// 資源
        resource: Resource,
        /// 割り当ての合計
        owed: u8,
    },
    /// 捨てる必要がある(R-030)
    DiscardRequired {
        /// 席
        seat: Seat,
        /// 捨てる枚数
        count: u8,
    },
    /// 捨てた(R-033)
    Discarded {
        /// 席
        seat: Seat,
        /// 捨てた組
        cards: Bundle,
    },
    /// 砂嵐を動かした(R-035)
    StormMoved {
        /// 席
        seat: Seat,
        /// タイル
        at: HexId,
    },
    /// 1 枚奪った(R-035)。`card` は thief と victim(と審判)だけに見える
    Stole {
        /// 奪った席
        thief: Seat,
        /// 奪われた席
        victim: Seat,
        /// 奪った資源。thief と victim(と審判)だけに見える(ほかの役割には `None`。ルールは `Some` で出す)
        card: Option<Resource>,
    },
    /// 宿場町を建てた(R-052)
    TownBuilt {
        /// 席
        seat: Seat,
        /// 頂点
        at: VertexId,
    },
    /// 計画カードを買った(R-053)。`kind` は本人(と審判)だけに見える
    Bought {
        /// 席
        seat: Seat,
        /// 種類。本人(と審判)だけに見える(ほかの役割には `None`。ルールは `Some` で出す)
        kind: Option<PlanKind>,
    },
    /// 申し出(R-060)
    Offered {
        /// 手番の席
        seat: Seat,
        /// 渡す組
        give: Bundle,
        /// 受け取る組
        get: Bundle,
    },
    /// 答えた(R-061)
    Answered {
        /// 席
        seat: Seat,
        /// 受けたか
        accept: bool,
    },
    /// 交易が成立した(R-062)
    Traded {
        /// 手番の席
        seat: Seat,
        /// 相手
        partner: Seat,
        /// 手番の席が渡した組
        give: Bundle,
        /// 手番の席が受け取った組
        get: Bundle,
    },
    /// 申し出が閉じた(R-061 / R-064)
    OfferClosed {
        /// 手番の席
        seat: Seat,
        /// 理由
        reason: CloseReason,
    },
    /// 市場の交易(R-065)
    BankTraded {
        /// 席
        seat: Seat,
        /// 渡した資源
        give: Resource,
        /// 渡した枚数(比率)
        count: u8,
        /// 受け取った資源(1 枚)
        get: Resource,
    },
    /// 衛兵を使った(R-071)
    GuardPlayed {
        /// 席
        seat: Seat,
        /// 使った衛兵の数
        guards: u8,
    },
    /// 敷石を使った(R-072)
    PavingPlayed {
        /// 席
        seat: Seat,
    },
    /// 敷石の街道を置き終えた(R-072 / R-073)
    FreeTrailsEnded {
        /// 席
        seat: Seat,
        /// 置いた本数
        placed: u8,
    },
    /// 豊作を使った(R-074)
    PlentyPlayed {
        /// 席
        seat: Seat,
        /// 受け取った組
        cards: Bundle,
    },
    /// 買い占めを使った(R-075)
    Hoarded {
        /// 席
        seat: Seat,
        /// 資源
        resource: Resource,
        /// 他の席(席の順)から取った枚数(0 枚の席も含む)
        taken: Vec<(Seat, u8)>,
    },
    /// 称号が移った(R-031)
    TitleChanged {
        /// 称号
        title: Title,
        /// 前の持ち主
        from: Option<Seat>,
        /// 新しい持ち主
        to: Option<Seat>,
        /// 新しい持ち主の街道の長さか衛兵の数(持ち主なしは 0)
        size: u8,
    },
    /// 手番を終えた(R-080)
    TurnEnded {
        /// 席
        seat: Seat,
        /// 手番の通し番号
        turn: u32,
    },
    /// 記念碑を公開した(R-090 / R-091)
    Revealed {
        /// 席
        seat: Seat,
        /// 記念碑の数
        monuments: u8,
    },
    /// 勝った(R-090)
    Won {
        /// 席
        seat: Seat,
        /// 得点
        vp: u8,
    },
    /// 決着(R-090 / R-091)
    Finished {
        /// 結果のラベル
        result: String,
        /// 順位(K-22 の文字列)
        ranking: String,
    },
    /// 無効なコマンド
    Ignored {
        /// 出した席(席を取らない仕込みは `None`)
        seat: Option<Seat>,
        /// 理由
        reason: Ignore,
    },
    /// 仕込み: 資源を配った(R-100)
    Granted {
        /// 席
        seat: Seat,
        /// 組
        cards: Bundle,
    },
    /// 仕込み: 次の目(R-101)
    Rigged {
        /// 1 つ目
        a: u8,
        /// 2 つ目
        b: u8,
    },
    /// 仕込み: 山札の先頭(R-102)
    Stacked {
        /// 種類
        kind: PlanKind,
    },
}

// ---------------------------------------------------------------------------
// ルールの部品
// ---------------------------------------------------------------------------

/// 費用(K-10)。
pub mod cost {
    use super::Bundle;
    /// 街道: salt 1, spice 1
    pub const TRAIL: Bundle = Bundle([1, 1, 0, 0, 0]);
    /// 野営地: salt 1, spice 1, cloth 1, water 1
    pub const CAMP: Bundle = Bundle([1, 1, 1, 1, 0]);
    /// 宿場町: water 3, copper 2
    pub const TOWN: Bundle = Bundle([0, 0, 0, 3, 2]);
    /// 計画カード: cloth 1, water 1, copper 1
    pub const PLAN: Bundle = Bundle([0, 0, 1, 1, 1]);
}

/// 銀行から席へ移す(足りることを確かめてから呼ぶ)。
fn from_bank(game: &mut Game, seat: Seat, cards: Bundle) {
    game.bank = game.bank.minus(&cards);
    let s = game.seat_mut(seat);
    s.hand = s.hand.plus(&cards);
}

/// 席から銀行へ移す(足りることを確かめてから呼ぶ)。
fn to_bank(game: &mut Game, seat: Seat, cards: Bundle) {
    let s = game.seat_mut(seat);
    s.hand = s.hand.minus(&cards);
    game.bank = game.bank.plus(&cards);
}

/// 種類の順に並べた列から 1 枚を取り除く。
fn remove_card(list: &mut Vec<PlanKind>, kind: PlanKind) {
    if let Some(i) = list.iter().position(|k| *k == kind) {
        list.remove(i);
    }
}

/// R-031 称号の判定。`guard` は衛兵を使った席(R-071 のときだけ)。変わったら `TitleChanged`。
fn update_titles(game: &mut Game, guard: Option<Seat>, events: &mut Vec<Event>) {
    let holder = check::route_holder(game, game.route);
    if holder != game.route {
        let size = holder.map_or(0, |s| game.trail_length(s));
        events.push(Event::TitleChanged {
            title: Title::TradeRoute,
            from: game.route,
            to: holder,
            size,
        });
        game.route = holder;
    }
    if let Some(s) = guard {
        let k = game.seat(s).guards;
        let takes = k >= GARRISON_MIN
            && match game.garrison {
                None => true,
                Some(h) => h != s && k > game.seat(h).guards,
            };
        if takes {
            events.push(Event::TitleChanged {
                title: Title::Garrison,
                from: game.garrison,
                to: Some(s),
                size: k,
            });
            game.garrison = Some(s);
        }
    }
}

/// 記念碑の公開と決着(R-090 / R-091 の共通部分)。
fn finish(game: &mut Game, result: String, events: &mut Vec<Event>) {
    for i in 0..game.players() {
        let seat = Seat::from_index(i);
        let monuments = game.monuments(seat);
        if monuments > 0 {
            events.push(Event::Revealed { seat, monuments });
        }
    }
    if result != "timeout" {
        events.push(Event::Won {
            seat: game.current,
            vp: game.vp(game.current),
        });
    }
    game.phase = Phase::Over {
        result: result.clone(),
    };
    let ranking = standings(game)
        .map(|s| s.ranking_text())
        .unwrap_or_default();
    events.push(Event::Finished { result, ranking });
}

/// R-090 勝利の判定。局面が Setup・Over のときは判定しない。
fn judge(game: &mut Game, events: &mut Vec<Event>) {
    if matches!(game.phase, Phase::Setup { .. } | Phase::Over { .. }) {
        return;
    }
    if game.vp(game.current) >= game.config.target {
        let result = format!("{}_win", game.current);
        finish(game, result, events);
    }
}

/// R-081 手番を始める。
fn start_turn(game: &mut Game, events: &mut Vec<Event>) {
    game.turn += 1;
    game.phase = Phase::BeforeRoll;
    events.push(Event::TurnStarted {
        turn: game.turn,
        seat: game.current,
    });
    judge(game, events);
}

/// 受け付けたコマンドの結果(R-090 を最後に判定する)。
fn accepted(mut game: Game, mut events: Vec<Event>) -> Outcome {
    judge(&mut game, &mut events);
    Outcome {
        state: game,
        events,
    }
}

fn ignored(game: Game, seat: Option<Seat>, reason: Ignore) -> Outcome {
    Outcome::only_event(game, Event::Ignored { seat, reason })
}

/// 敷石の街道を置き終えるか(R-073)。終えるなら `FreeTrailsEnded` を出して元の局面へ。
fn end_free_trails_if_done(
    game: &mut Game,
    left: u8,
    placed: u8,
    resume: Resume,
    events: &mut Vec<Event>,
) {
    let seat = game.current;
    if left == 0 || check::trails_left(game, seat) == 0 || !check::any_trail_spot(game, seat) {
        events.push(Event::FreeTrailsEnded { seat, placed });
        game.phase = resume.phase();
    } else {
        game.phase = Phase::FreeTrails {
            left,
            placed,
            resume,
        };
    }
}

/// 出力の型。
pub type Outcome = omochabox::Outcome<Game, Event>;

// ---------------------------------------------------------------------------
// ルール
// ---------------------------------------------------------------------------

/// ルールの宣言(4 章のコマンド)。
#[omochabox::rules]
pub mod rules {
    use super::*;

    /// R-010 卓の設定。
    #[rule(command)]
    pub fn setup(
        game: Game,
        seat: Seat,
        players: u8,
        seed: u64,
        layout: Layout,
        target: u8,
        max_turns: u32,
    ) -> Outcome {
        let config = Config {
            players,
            seed,
            layout,
            target,
            max_turns,
        };
        if let Err(r) = check::setup(&game, seat, &config) {
            return ignored(game, Some(seat), r);
        }
        let game = Game::new(config);
        Outcome::only_event(
            game,
            Event::Configured {
                players,
                seed: Some(seed),
                layout,
                target,
                max_turns,
            },
        )
    }

    /// R-020 初期配置の野営地 / R-050 野営地。
    #[rule(command)]
    pub fn camp(game: Game, seat: Seat, at: VertexId) -> Outcome {
        if let Err(r) = check::camp(&game, seat, at) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        let mut events = Vec::new();
        let v = at.index().unwrap_or(0);
        if let Phase::Setup { index, .. } = game.phase {
            game.vertices[v] = Some(Building {
                owner: seat,
                kind: BuildingKind::Camp,
            });
            game.phase = Phase::Setup {
                index,
                camped: Some(at),
            };
            events.push(Event::Camped { seat, at });
            if index as usize >= game.players() {
                let mut cards = Bundle::EMPTY;
                for &h in &geometry().vertex_hexes[v] {
                    if let Some(r) = game.board.terrain[h].resource() {
                        cards.add(r, 1);
                    }
                }
                let cards = Bundle(std::array::from_fn(|i| cards.0[i].min(game.bank.0[i])));
                if !cards.is_empty() {
                    from_bank(&mut game, seat, cards);
                    events.push(Event::StartingResources { seat, cards });
                }
            }
        } else {
            to_bank(&mut game, seat, cost::CAMP);
            game.vertices[v] = Some(Building {
                owner: seat,
                kind: BuildingKind::Camp,
            });
            events.push(Event::Camped { seat, at });
        }
        update_titles(&mut game, None, &mut events);
        accepted(game, events)
    }

    /// R-021 初期配置の街道 / R-051 街道 / R-073 敷石の街道。
    #[rule(command)]
    pub fn trail(game: Game, seat: Seat, at: EdgeId) -> Outcome {
        if let Err(r) = check::trail(&game, seat, at) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        let mut events = Vec::new();
        let e = at.index().unwrap_or(0);
        game.edges[e] = Some(seat);
        match game.phase.clone() {
            Phase::Setup { index, .. } => {
                events.push(Event::TrailBuilt {
                    seat,
                    at,
                    free: true,
                });
                update_titles(&mut game, None, &mut events);
                let next = index + 1;
                let n = game.players();
                if next as usize == 2 * n {
                    events.push(Event::SetupEnded);
                    game.current = Seat::P1;
                    start_turn(&mut game, &mut events);
                } else {
                    game.phase = Phase::Setup {
                        index: next,
                        camped: None,
                    };
                    game.current = check::placer(n, next);
                }
            }
            Phase::FreeTrails {
                left,
                placed,
                resume,
            } => {
                events.push(Event::TrailBuilt {
                    seat,
                    at,
                    free: true,
                });
                update_titles(&mut game, None, &mut events);
                end_free_trails_if_done(&mut game, left - 1, placed + 1, resume, &mut events);
            }
            _ => {
                to_bank(&mut game, seat, cost::TRAIL);
                events.push(Event::TrailBuilt {
                    seat,
                    at,
                    free: false,
                });
                update_titles(&mut game, None, &mut events);
            }
        }
        accepted(game, events)
    }

    /// R-052 宿場町。
    #[rule(command)]
    pub fn town(game: Game, seat: Seat, at: VertexId) -> Outcome {
        if let Err(r) = check::town(&game, seat, at) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        to_bank(&mut game, seat, cost::TOWN);
        game.vertices[at.index().unwrap_or(0)] = Some(Building {
            owner: seat,
            kind: BuildingKind::Town,
        });
        accepted(game, vec![Event::TownBuilt { seat, at }])
    }

    /// R-053 計画カードを買う。
    #[rule(command)]
    pub fn buy(game: Game, seat: Seat) -> Outcome {
        if let Err(r) = check::buy(&game, seat) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        to_bank(&mut game, seat, cost::PLAN);
        let kind = game.deck.remove(0);
        let s = game.seat_mut(seat);
        s.fresh.push(kind);
        s.fresh.sort();
        accepted(
            game,
            vec![Event::Bought {
                seat,
                kind: Some(kind),
            }],
        )
    }

    /// R-030 サイコロ(R-032 生産)。
    #[rule(command)]
    pub fn roll(game: Game, seat: Seat) -> Outcome {
        if let Err(r) = check::roll(&game, seat) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        let (a, b) = match game.rigged.take() {
            Some(d) => d,
            None => {
                let a = game.rng.range(1, 6) as u8;
                let b = game.rng.range(1, 6) as u8;
                (a, b)
            }
        };
        let sum = a + b;
        let mut events = vec![Event::Rolled { seat, a, b, sum }];
        if sum == 7 {
            let mut pending = SeatSet::EMPTY;
            let mut owed = [0u8; MAX_PLAYERS];
            for (i, s) in game.seats.iter().enumerate() {
                let n = s.hand.total();
                if n >= 8 {
                    let s = Seat::from_index(i);
                    let count = (n / 2) as u8;
                    pending = pending.with(s);
                    owed[i] = count;
                    events.push(Event::DiscardRequired { seat: s, count });
                }
            }
            game.phase = if pending.is_empty() {
                Phase::Storm {
                    resume: Resume::Main,
                }
            } else {
                Phase::Discard { pending, owed }
            };
        } else {
            produce(&mut game, sum, &mut events);
            game.phase = Phase::Main;
        }
        accepted(game, events)
    }

    /// R-033 捨て札。
    #[rule(command)]
    pub fn discard(game: Game, seat: Seat, cards: Bundle) -> Outcome {
        if let Err(r) = check::discard(&game, seat, cards) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        to_bank(&mut game, seat, cards);
        if let Phase::Discard { pending, owed } = game.phase {
            let pending = pending.without(seat);
            let mut owed = owed;
            owed[seat.index()] = 0;
            game.phase = if pending.is_empty() {
                Phase::Storm {
                    resume: Resume::Main,
                }
            } else {
                Phase::Discard { pending, owed }
            };
        }
        accepted(game, vec![Event::Discarded { seat, cards }])
    }

    /// R-035 砂嵐。
    #[rule(command)]
    pub fn raid(game: Game, seat: Seat, at: HexId, victim: Victim) -> Outcome {
        if let Err(r) = check::raid(&game, seat, at, victim) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        game.storm = at;
        let mut events = vec![Event::StormMoved { seat, at }];
        if let Victim::Seat(v) = victim {
            let cards = game.seat(v).hand.cards();
            let card = cards[game.rng.index(cards.len())];
            game.seat_mut(v).hand.take(card, 1);
            game.seat_mut(seat).hand.add(card, 1);
            events.push(Event::Stole {
                thief: seat,
                victim: v,
                card: Some(card),
            });
        }
        if let Phase::Storm { resume } = game.phase {
            game.phase = resume.phase();
        }
        accepted(game, events)
    }

    /// R-071 衛兵。
    #[rule(command)]
    pub fn guard(game: Game, seat: Seat) -> Outcome {
        if let Err(r) = check::plan(&game, seat, PlanKind::Guard) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        let resume = resume_of(&game.phase);
        remove_card(&mut game.seat_mut(seat).ready, PlanKind::Guard);
        game.plan_played = true;
        game.seat_mut(seat).guards += 1;
        let guards = game.seat(seat).guards;
        let mut events = vec![Event::GuardPlayed { seat, guards }];
        update_titles(&mut game, Some(seat), &mut events);
        game.phase = Phase::Storm { resume };
        accepted(game, events)
    }

    /// R-072 敷石。
    #[rule(command)]
    pub fn paving(game: Game, seat: Seat) -> Outcome {
        if let Err(r) = check::plan(&game, seat, PlanKind::Paving) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        let resume = resume_of(&game.phase);
        remove_card(&mut game.seat_mut(seat).ready, PlanKind::Paving);
        game.spent.push(PlanKind::Paving);
        game.plan_played = true;
        let mut events = vec![Event::PavingPlayed { seat }];
        let left = check::trails_left(&game, seat).min(2) as u8;
        end_free_trails_if_done(&mut game, left, 0, resume, &mut events);
        accepted(game, events)
    }

    /// R-074 豊作。
    #[rule(command)]
    pub fn plenty(game: Game, seat: Seat, cards: Bundle) -> Outcome {
        if let Err(r) = check::plenty(&game, seat, cards) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        remove_card(&mut game.seat_mut(seat).ready, PlanKind::Plenty);
        game.spent.push(PlanKind::Plenty);
        game.plan_played = true;
        from_bank(&mut game, seat, cards);
        accepted(game, vec![Event::PlentyPlayed { seat, cards }])
    }

    /// R-075 買い占め。
    #[rule(command)]
    pub fn hoard(game: Game, seat: Seat, resource: Resource) -> Outcome {
        if let Err(r) = check::plan(&game, seat, PlanKind::Hoard) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        remove_card(&mut game.seat_mut(seat).ready, PlanKind::Hoard);
        game.spent.push(PlanKind::Hoard);
        game.plan_played = true;
        let mut taken = Vec::new();
        for i in 0..game.players() {
            let other = Seat::from_index(i);
            if other == seat {
                continue;
            }
            let n = game.seat(other).hand.get(resource);
            game.seat_mut(other).hand.take(resource, n);
            game.seat_mut(seat).hand.add(resource, n);
            taken.push((other, n));
        }
        accepted(
            game,
            vec![Event::Hoarded {
                seat,
                resource,
                taken,
            }],
        )
    }

    /// R-060 申し出。
    #[rule(command)]
    pub fn offer(game: Game, seat: Seat, give: Bundle, get: Bundle) -> Outcome {
        if let Err(r) = check::offer(&game, seat, give, get) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        game.offers += 1;
        let answers = std::array::from_fn(|i| {
            if i < game.players() && i != seat.index() {
                Answer::Pending
            } else {
                Answer::Rejected
            }
        });
        game.phase = Phase::Trade {
            offer: Offer {
                from: seat,
                give,
                get,
                answers,
            },
        };
        accepted(game, vec![Event::Offered { seat, give, get }])
    }

    /// R-061 受ける。
    #[rule(command)]
    pub fn accept(game: Game, seat: Seat) -> Outcome {
        answer(game, seat, true)
    }

    /// R-061 断る。
    #[rule(command)]
    pub fn reject(game: Game, seat: Seat) -> Outcome {
        answer(game, seat, false)
    }

    /// R-062 成立。
    #[rule(command)]
    pub fn deal(game: Game, seat: Seat, partner: Seat) -> Outcome {
        if let Err(r) = check::deal(&game, seat, partner) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        let Phase::Trade { offer } = game.phase.clone() else {
            return ignored(game, Some(seat), Ignore::WrongPhase);
        };
        {
            let s = game.seat_mut(seat);
            s.hand = s.hand.minus(&offer.give).plus(&offer.get);
        }
        {
            let p = game.seat_mut(partner);
            p.hand = p.hand.minus(&offer.get).plus(&offer.give);
        }
        game.phase = Phase::Main;
        accepted(
            game,
            vec![Event::Traded {
                seat,
                partner,
                give: offer.give,
                get: offer.get,
            }],
        )
    }

    /// R-064 取り下げ。
    #[rule(command)]
    pub fn withdraw(game: Game, seat: Seat) -> Outcome {
        if let Err(r) = check::withdraw(&game, seat) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        game.phase = Phase::Main;
        accepted(
            game,
            vec![Event::OfferClosed {
                seat,
                reason: CloseReason::Withdrawn,
            }],
        )
    }

    /// R-065 市場の交易。
    #[rule(command)]
    pub fn bank(game: Game, seat: Seat, give: Resource, get: Resource) -> Outcome {
        if let Err(r) = check::bank(&game, seat, give, get) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        let count = check::ratio(&game, seat, give);
        to_bank(&mut game, seat, Bundle::of(give, count));
        from_bank(&mut game, seat, Bundle::of(get, 1));
        accepted(
            game,
            vec![Event::BankTraded {
                seat,
                give,
                count,
                get,
            }],
        )
    }

    /// R-080 手番を終える(R-081 / R-091)。
    #[rule(command)]
    pub fn pass(game: Game, seat: Seat) -> Outcome {
        if let Err(r) = check::pass(&game, seat) {
            return ignored(game, Some(seat), r);
        }
        let mut game = game;
        {
            let s = game.seat_mut(seat);
            let fresh = std::mem::take(&mut s.fresh);
            s.ready.extend(fresh);
            s.ready.sort();
        }
        game.plan_played = false;
        game.offers = 0;
        let mut events = vec![Event::TurnEnded {
            seat,
            turn: game.turn,
        }];
        if game.config.max_turns > 0 && game.turn == game.config.max_turns {
            finish(&mut game, "timeout".to_string(), &mut events);
        } else {
            game.current = Seat::from_index((seat.index() + 1) % game.players());
            start_turn(&mut game, &mut events);
        }
        accepted(game, events)
    }

    /// R-100 資源を配る(仕込み)。
    #[rule(command, staging)]
    pub fn grant(game: Game, seat: Seat, cards: Bundle) -> Outcome {
        if matches!(game.phase, Phase::Over { .. }) {
            return ignored(game, Some(seat), Ignore::GameOver);
        }
        if seat.index() >= game.players() {
            return ignored(game, Some(seat), Ignore::NoSuchSeat);
        }
        if !game.bank.contains(&cards) {
            return ignored(game, Some(seat), Ignore::BankEmpty);
        }
        let mut game = game;
        from_bank(&mut game, seat, cards);
        accepted(game, vec![Event::Granted { seat, cards }])
    }

    /// R-101 次の目(仕込み)。
    #[rule(command, staging)]
    pub fn rig(game: Game, a: u8, b: u8) -> Outcome {
        if matches!(game.phase, Phase::Over { .. }) {
            return ignored(game, None, Ignore::GameOver);
        }
        if !(1..=6).contains(&a) || !(1..=6).contains(&b) {
            return ignored(game, None, Ignore::BadDice);
        }
        let mut game = game;
        game.rigged = Some((a, b));
        accepted(game, vec![Event::Rigged { a, b }])
    }

    /// R-102 山札の先頭(仕込み)。
    #[rule(command, staging)]
    pub fn stack(game: Game, kind: PlanKind) -> Outcome {
        if matches!(game.phase, Phase::Over { .. }) {
            return ignored(game, None, Ignore::GameOver);
        }
        let Some(i) = game.deck.iter().position(|k| *k == kind) else {
            return ignored(game, None, Ignore::NoCard);
        };
        let mut game = game;
        let card = game.deck.remove(i);
        game.deck.insert(0, card);
        accepted(game, vec![Event::Stacked { kind }])
    }

    #[rule(status)]
    pub fn status(state: &Game) -> omochabox::Status {
        // 決着は結果のラベル + 数値 + 順位(K-22)、入力待ちは待っている席(R-095)。
        if let Some(st) = view::standings(state) {
            let mut status = omochabox::Status::finished(st.result);
            for (name, value) in st.metrics {
                status = status.attr(name, value);
            }
            return status.ranked(
                st.ranking
                    .iter()
                    .map(|g| g.iter().map(|s| s.to_string()).collect::<Vec<_>>()),
            );
        }
        omochabox::Status::awaiting_from(view::waiting_for(state).iter().map(|s| s.to_string()))
    }

    #[rule(clock)]
    pub fn clock(state: &Game) -> Option<u64> {
        Some(state.turn as u64)
    }
}

/// 今の局面(BeforeRoll か Main)から、割り込みの後に戻る先。
fn resume_of(phase: &Phase) -> Resume {
    match phase {
        Phase::BeforeRoll => Resume::BeforeRoll,
        _ => Resume::Main,
    }
}

/// R-061 の本体(accept / reject の共通)。
fn answer(game: Game, seat: Seat, accept: bool) -> Outcome {
    if let Err(r) = check::answer(&game, seat, accept) {
        return ignored(game, Some(seat), r);
    }
    let mut game = game;
    let mut events = vec![Event::Answered { seat, accept }];
    if let Phase::Trade { offer } = &mut game.phase {
        offer.answers[seat.index()] = if accept {
            Answer::Accepted
        } else {
            Answer::Rejected
        };
        let all_rejected = offer.answers.iter().all(|a| *a == Answer::Rejected);
        let from = offer.from;
        if all_rejected {
            game.phase = Phase::Main;
            events.push(Event::OfferClosed {
                seat: from,
                reason: CloseReason::AllRejected,
            });
        }
    }
    accepted(game, events)
}

/// R-032 生産(K-03 の配分)。
fn produce(game: &mut Game, sum: u8, events: &mut Vec<Event>) {
    let g = geometry();
    let mut owed = [[0u8; 5]; MAX_PLAYERS];
    for h in 0..HEXES {
        if game.board.number[h] != sum || game.storm.index() == Some(h) {
            continue;
        }
        let Some(r) = game.board.terrain[h].resource() else {
            continue;
        };
        for &v in &g.corners[h] {
            if let Some(b) = game.vertices[v] {
                let n = match b.kind {
                    BuildingKind::Camp => 1,
                    BuildingKind::Town => 2,
                };
                owed[b.owner.index()][r.index()] += n;
            }
        }
    }
    let mut received = [Bundle::EMPTY; MAX_PLAYERS];
    let mut shortages = Vec::new();
    for r in Resource::ALL {
        let ri = r.index();
        let total: u8 = owed.iter().map(|o| o[ri]).sum();
        let bank = game.bank.get(*r);
        let takers: Vec<usize> = (0..MAX_PLAYERS).filter(|&s| owed[s][ri] > 0).collect();
        if total <= bank {
            for &s in &takers {
                received[s].add(*r, owed[s][ri]);
            }
        } else if takers.len() == 1 {
            received[takers[0]].add(*r, bank);
        } else {
            shortages.push(Event::Shortage {
                resource: *r,
                owed: total,
            });
        }
    }
    for (i, cards) in received.iter().enumerate() {
        if !cards.is_empty() {
            let seat = Seat::from_index(i);
            from_bank(game, seat, *cards);
            events.push(Event::Produced {
                seat,
                cards: *cards,
            });
        }
    }
    events.extend(shortages);
}

/// 誰に何が見えるか(公開範囲)。`_` なしの match で、イベントを足すとここがコンパイルエラーになる。
///
/// - 奪った札は奪った席と奪われた席、買った計画カードの種類は買った席だけ。ほかの役割は伏せた形(`None`)を観測する
/// - シードは審判だけ(`Configured` の `seed` を伏せる。山札の並びとサイコロを再現できるため)
/// - 無効なコマンド(`Ignored`)は出した席だけ(席を取らない仕込みの `Ignored` は審判だけ)
/// - 仕込みの出来事(`Granted` / `Rigged` / `Stacked`)は審判だけ。仕込みのコマンドの行も既定の `command_scope` で審判だけ
impl omochabox::Visibility for rules::Rules {
    type Role = Role;

    fn roles(state: &Game) -> Vec<Role> {
        let mut roles = vec![Role::Spectator];
        roles.extend((0..state.players()).map(|i| Role::Seat(Seat::from_index(i))));
        roles
    }

    /// `setup` の行はシードを含むので、出した席と審判だけ。仕込みは既定どおり審判だけ。
    fn command_scope(command: &rules::Command) -> omochabox::Scope<Role, rules::Command> {
        use omochabox::RuleSet;
        use omochabox::Scope;
        if let rules::Command::Setup { seat, .. } = command {
            return Scope::Only(vec![Role::Seat(*seat)]);
        }
        if rules::Rules::is_staging(command) {
            Scope::Only(Vec::new())
        } else {
            Scope::All
        }
    }

    fn event_scope(event: &Event) -> omochabox::Scope<Role, Event> {
        use omochabox::Scope;
        use Event::*;
        match event {
            Stole { thief, victim, .. } => Scope::Redacted {
                full: vec![Role::Seat(*thief), Role::Seat(*victim)],
                others: Stole {
                    thief: *thief,
                    victim: *victim,
                    card: None,
                },
            },
            Bought { seat, .. } => Scope::Redacted {
                full: vec![Role::Seat(*seat)],
                others: Bought {
                    seat: *seat,
                    kind: None,
                },
            },
            Configured {
                players,
                layout,
                target,
                max_turns,
                ..
            } => Scope::Redacted {
                full: Vec::new(),
                others: Configured {
                    players: *players,
                    seed: None,
                    layout: *layout,
                    target: *target,
                    max_turns: *max_turns,
                },
            },
            Ignored { seat, .. } => Scope::Only(seat.map(Role::Seat).into_iter().collect()),
            Granted { .. } | Rigged { .. } | Stacked { .. } => Scope::Only(Vec::new()),
            Camped { .. }
            | StartingResources { .. }
            | TrailBuilt { .. }
            | SetupEnded
            | TurnStarted { .. }
            | Rolled { .. }
            | Produced { .. }
            | Shortage { .. }
            | DiscardRequired { .. }
            | Discarded { .. }
            | StormMoved { .. }
            | TownBuilt { .. }
            | Offered { .. }
            | Answered { .. }
            | Traded { .. }
            | OfferClosed { .. }
            | BankTraded { .. }
            | GuardPlayed { .. }
            | PavingPlayed { .. }
            | FreeTrailsEnded { .. }
            | PlentyPlayed { .. }
            | Hoarded { .. }
            | TitleChanged { .. }
            | TurnEnded { .. }
            | Revealed { .. }
            | Won { .. }
            | Finished { .. } => Scope::All,
        }
    }
}
