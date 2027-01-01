//! 待つ席(R-095)・見え方(R-096)・選べる操作(R-097)・順位表(R-098 / K-22)。

use super::board::{Board, EdgeId, HexId, VertexId, EDGES, HEXES, VERTICES};
use super::bundle::{Bundle, Resource};
use super::check::{self, Visible};
use super::rules::Command;
use super::{Answer, Building, Game, Layout, Phase, PlanKind, Seat, Victim};

use omochabox::Arg;

/// 役割(`omochabox::Visibility::Role`): 観戦者と各席。審判は役割に含めない(役割を指定しない見る人が審判)。
/// 名前は `spectator` / `p1`〜`p4`(台本・CLI の `--as`・`Status::awaiting_from` と同じ表記)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "役割")]
pub enum Role {
    /// 観戦者(公開の情報だけ)
    Spectator,
    /// 席(公開の情報と自分の分。人数の外の席は観戦者と同じに伏せる)
    Seat(Seat),
}

/// R-095 待つ席(今コマンドを受け付ける席の昇順)。
pub fn waiting_for(game: &Game) -> Vec<Seat> {
    let mut out = match &game.phase {
        Phase::Setup { index, .. } => vec![check::placer(game.players(), *index)],
        Phase::BeforeRoll | Phase::Storm { .. } | Phase::Main | Phase::FreeTrails { .. } => {
            vec![game.current]
        }
        Phase::Discard { pending, .. } => pending.seats(),
        Phase::Trade { offer } => {
            let mut v = vec![game.current];
            for (i, answer) in offer.answers.iter().enumerate().take(game.players()) {
                if *answer == Answer::Pending {
                    v.push(Seat::from_index(i));
                }
            }
            v
        }
        Phase::Over { .. } => Vec::new(),
    };
    out.sort();
    out.dedup();
    out
}

/// 席ごとの見え方。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SeatSummary {
    /// 手札の枚数(全員)
    pub hand_count: u8,
    /// 使える計画カードの枚数(全員)
    pub ready_count: u8,
    /// この手番に買った計画カードの枚数(全員)
    pub fresh_count: u8,
    /// 使った衛兵の数(全員)
    pub guards: u8,
    /// 公開の得点(全員)
    pub public_vp: u8,
    /// 街道の長さ(全員)
    pub trail_length: u8,
    /// 手札の種類(本人と審判)
    pub hand: Option<Bundle>,
    /// 使える計画カードの種類(本人と審判)
    pub ready: Option<Vec<PlanKind>>,
    /// この手番に買った計画カードの種類(本人と審判)
    pub fresh: Option<Vec<PlanKind>>,
    /// 記念碑を含む得点(本人と審判。決着の後は全員)
    pub vp: Option<u8>,
    /// 記念碑の数(本人と審判。決着の後は全員)
    pub monuments: Option<u8>,
}

/// 見え方: 見る人に見せてよい状態だけを持つ値(R-096)。乱数は持たない。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct View {
    /// 見る人(`None` は審判)
    pub viewer: Option<Role>,
    /// 人数
    pub players: u8,
    /// 目標点
    pub target: u8,
    /// 手番の上限
    pub max_turns: u32,
    /// 盤の作り方
    pub layout: Layout,
    /// 盤
    pub board: Board,
    /// 局面(捨てる枚数・申し出と答えを含む)
    pub phase: Phase,
    /// 手番の席
    pub current: Seat,
    /// 手番の通し番号
    pub turn: u32,
    /// この手番に計画カードを使ったか
    pub plan_played: bool,
    /// この手番の申し出の回数
    pub offers: u8,
    /// 建物
    pub vertices: [Option<Building>; VERTICES],
    /// 街道
    pub edges: [Option<Seat>; EDGES],
    /// 銀行
    pub bank: Bundle,
    /// 山札の枚数
    pub deck_len: usize,
    /// 砂嵐
    pub storm: HexId,
    /// 隊商路の持ち主
    pub route: Option<Seat>,
    /// 守備隊の持ち主
    pub garrison: Option<Seat>,
    /// 各席
    pub seats: Vec<SeatSummary>,
    /// 山札の並び(審判だけ)
    pub deck: Option<Vec<PlanKind>>,
    /// 仕込みの次の目(審判だけ)
    pub rigged: Option<(u8, u8)>,
}

/// R-096 見え方。`viewer` は役割(`None` は審判。見本の規約)。
pub fn view(game: &Game, viewer: Option<Role>) -> View {
    let over = matches!(game.phase, Phase::Over { .. });
    let referee = viewer.is_none();
    let seats = (0..game.players())
        .map(|i| {
            let seat = Seat::from_index(i);
            let s = game.seat(seat);
            let own = referee || viewer == Some(Role::Seat(seat));
            SeatSummary {
                hand_count: s.hand.total() as u8,
                ready_count: s.ready.len() as u8,
                fresh_count: s.fresh.len() as u8,
                guards: s.guards,
                public_vp: check::public_vp(game, seat),
                trail_length: game.trail_length(seat),
                hand: own.then_some(s.hand),
                ready: own.then(|| s.ready.clone()),
                fresh: own.then(|| s.fresh.clone()),
                vp: (own || over).then(|| game.vp(seat)),
                monuments: (own || over).then(|| game.monuments(seat)),
            }
        })
        .collect();
    View {
        viewer,
        players: game.config.players,
        target: game.config.target,
        max_turns: game.config.max_turns,
        layout: game.config.layout,
        board: game.board.clone(),
        phase: game.phase.clone(),
        current: game.current,
        turn: game.turn,
        plan_played: game.plan_played,
        offers: game.offers,
        vertices: game.vertices,
        edges: game.edges,
        bank: game.bank,
        deck_len: game.deck.len(),
        storm: game.storm,
        route: game.route,
        garrison: game.garrison,
        seats,
        deck: referee.then(|| game.deck.clone()),
        rigged: if referee { game.rigged } else { None },
    }
}

impl Visible for View {
    fn players(&self) -> usize {
        self.seats.len()
    }
    fn phase(&self) -> &Phase {
        &self.phase
    }
    fn current(&self) -> Seat {
        self.current
    }
    fn plan_played(&self) -> bool {
        self.plan_played
    }
    fn offers(&self) -> u8 {
        self.offers
    }
    fn board(&self) -> &Board {
        &self.board
    }
    fn vertices(&self) -> &[Option<Building>; VERTICES] {
        &self.vertices
    }
    fn edges(&self) -> &[Option<Seat>; EDGES] {
        &self.edges
    }
    fn storm(&self) -> HexId {
        self.storm
    }
    fn bank(&self) -> Bundle {
        self.bank
    }
    fn deck_len(&self) -> usize {
        self.deck_len
    }
    fn hand(&self, seat: Seat) -> Option<Bundle> {
        self.seats.get(seat.index()).and_then(|s| s.hand)
    }
    fn hand_count(&self, seat: Seat) -> u32 {
        self.seats
            .get(seat.index())
            .map_or(0, |s| s.hand_count as u32)
    }
    fn ready(&self, seat: Seat) -> Option<&[PlanKind]> {
        self.seats
            .get(seat.index())
            .and_then(|s| s.ready.as_deref())
    }
    fn route(&self) -> Option<Seat> {
        self.route
    }
    fn garrison(&self) -> Option<Seat> {
        self.garrison
    }
}

/// R-097 選べる操作: その席が今受け付けられる、仕込みでないコマンドのうち、引数を列挙できるもの。
/// `discard`・`offer`・`plenty`・`setup` は列挙しない(遊び手が自分で組む)。
pub fn choices(v: &View, me: Seat) -> Vec<Command> {
    let mut out = Vec::new();
    let mut push = |ok: bool, c: Command| {
        if ok {
            out.push(c);
        }
    };
    for x in 0..VERTICES {
        let at = VertexId::from_index(x);
        push(
            check::camp(v, me, at).is_ok(),
            Command::Camp { seat: me, at },
        );
        push(
            check::town(v, me, at).is_ok(),
            Command::Town { seat: me, at },
        );
    }
    for e in 0..EDGES {
        let at = EdgeId::from_index(e);
        push(
            check::trail(v, me, at).is_ok(),
            Command::Trail { seat: me, at },
        );
    }
    push(check::buy(v, me).is_ok(), Command::Buy { seat: me });
    push(check::roll(v, me).is_ok(), Command::Roll { seat: me });
    if matches!(v.phase, Phase::Storm { .. }) {
        for h in 0..HEXES {
            let at = HexId::from_index(h);
            let mut victims = vec![Victim::Nobody];
            victims.extend(check::raid_targets(v, me, h).into_iter().map(Victim::Seat));
            for victim in victims {
                push(
                    check::raid(v, me, at, victim).is_ok(),
                    Command::Raid {
                        seat: me,
                        at,
                        victim,
                    },
                );
            }
        }
    }
    push(
        check::plan(v, me, PlanKind::Guard).is_ok(),
        Command::Guard { seat: me },
    );
    push(
        check::plan(v, me, PlanKind::Paving).is_ok(),
        Command::Paving { seat: me },
    );
    for r in Resource::ALL {
        push(
            check::plan(v, me, PlanKind::Hoard).is_ok(),
            Command::Hoard {
                seat: me,
                resource: *r,
            },
        );
    }
    push(
        check::answer(v, me, true).is_ok(),
        Command::Accept { seat: me },
    );
    push(
        check::answer(v, me, false).is_ok(),
        Command::Reject { seat: me },
    );
    for i in 0..v.players() {
        let partner = Seat::from_index(i);
        push(
            check::deal(v, me, partner).is_ok(),
            Command::Deal { seat: me, partner },
        );
    }
    push(
        check::withdraw(v, me).is_ok(),
        Command::Withdraw { seat: me },
    );
    for give in Resource::ALL {
        for get in Resource::ALL {
            push(
                check::bank(v, me, *give, *get).is_ok(),
                Command::Bank {
                    seat: me,
                    give: *give,
                    get: *get,
                },
            );
        }
    }
    push(check::pass(v, me).is_ok(), Command::Pass { seat: me });
    out
}

/// 順位表(K-22)。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Standings {
    /// 結果のラベル(`p2_win` / `timeout`)
    pub result: String,
    /// 名前と値: vp_p1 … vp_pN、public_vp_p1 … public_vp_pN、turns(この順)
    pub metrics: Vec<(String, i64)>,
    /// 順位(組の並び。組の中は席の順)
    pub ranking: Vec<Vec<Seat>>,
}

impl Standings {
    /// `Finished` の ranking の文字列(組を `>`、組の中を `=` でつなぐ)。例: `p2>p1=p4>p3`。
    pub fn ranking_text(&self) -> String {
        self.ranking
            .iter()
            .map(|g| {
                g.iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
                    .join("=")
            })
            .collect::<Vec<_>>()
            .join(">")
    }
}

/// R-098 順位表(`Over` のときだけ `Some`)。
pub fn standings(game: &Game) -> Option<Standings> {
    let Phase::Over { result } = &game.phase else {
        return None;
    };
    let n = game.players();
    let seats: Vec<Seat> = (0..n).map(Seat::from_index).collect();
    let mut metrics = Vec::new();
    for s in &seats {
        metrics.push((format!("vp_{s}"), game.vp(*s) as i64));
    }
    for s in &seats {
        metrics.push((format!("public_vp_{s}"), check::public_vp(game, *s) as i64));
    }
    metrics.push(("turns".to_string(), game.turn as i64));

    let winner = result
        .strip_suffix("_win")
        .and_then(|w| w.parse::<Seat>().ok());
    let mut ranking: Vec<Vec<Seat>> = Vec::new();
    if let Some(w) = winner {
        ranking.push(vec![w]);
    }
    let mut rest: Vec<Seat> = seats.into_iter().filter(|s| Some(*s) != winner).collect();
    // vp の降順、同点は席の順(安定な並べ替え)
    rest.sort_by_key(|s| std::cmp::Reverse(game.vp(*s)));
    let mut last: Option<u8> = None;
    for s in rest {
        let vp = game.vp(s);
        match ranking.last_mut() {
            Some(group) if last == Some(vp) => group.push(s),
            _ => ranking.push(vec![s]),
        }
        last = Some(vp);
    }
    Some(Standings {
        result: result.clone(),
        metrics,
        ranking,
    })
}
