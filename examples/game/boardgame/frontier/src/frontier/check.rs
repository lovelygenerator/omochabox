//! 受理の検査(4 章の `Ignored` の表の順)と、盤の計算(K-04・K-20・K-30〜K-34)。
//!
//! 卓(`Game`)と見え方(`View`)の両方に使う(R-097: 選べる操作はルールの受理の検査と同じ関数で作る)。
//! 見え方で伏せた値(他人の手札の種類など)は `None` になり、その検査は通す(見る人には分からない)。

use super::board::{geometry, Board, EdgeId, HexId, Market, VertexId, EDGES, VERTICES};
use super::bundle::{Bundle, Resource};
use super::{
    cost, Answer, Building, BuildingKind, Config, Ignore, Phase, PlanKind, Seat, CAMP_PIECES,
    MAX_OFFERS, ROUTE_MIN, TOWN_PIECES, TRAIL_PIECES,
};

/// 検査に使う、卓と見え方に共通の読み取り。
pub trait Visible {
    /// 人数
    fn players(&self) -> usize;
    /// 局面
    fn phase(&self) -> &Phase;
    /// 手番の席
    fn current(&self) -> Seat;
    /// この手番に計画カードを使ったか
    fn plan_played(&self) -> bool;
    /// この手番の申し出の回数
    fn offers(&self) -> u8;
    /// 盤
    fn board(&self) -> &Board;
    /// 頂点ごとの建物
    fn vertices(&self) -> &[Option<Building>; VERTICES];
    /// 辺ごとの街道
    fn edges(&self) -> &[Option<Seat>; EDGES];
    /// 砂嵐のタイル
    fn storm(&self) -> HexId;
    /// 銀行
    fn bank(&self) -> Bundle;
    /// 山札の枚数
    fn deck_len(&self) -> usize;
    /// 手札の種類(伏せていれば `None`)
    fn hand(&self, seat: Seat) -> Option<Bundle>;
    /// 手札の枚数
    fn hand_count(&self, seat: Seat) -> u32;
    /// 使える計画カード(伏せていれば `None`)
    fn ready(&self, seat: Seat) -> Option<&[PlanKind]>;
    /// 隊商路の持ち主
    fn route(&self) -> Option<Seat>;
    /// 守備隊の持ち主
    fn garrison(&self) -> Option<Seat>;
}

impl Visible for super::Game {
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
        self.deck.len()
    }
    fn hand(&self, seat: Seat) -> Option<Bundle> {
        self.seats.get(seat.index()).map(|s| s.hand)
    }
    fn hand_count(&self, seat: Seat) -> u32 {
        self.seats.get(seat.index()).map_or(0, |s| s.hand.total())
    }
    fn ready(&self, seat: Seat) -> Option<&[PlanKind]> {
        self.seats.get(seat.index()).map(|s| s.ready.as_slice())
    }
    fn route(&self) -> Option<Seat> {
        self.route
    }
    fn garrison(&self) -> Option<Seat> {
        self.garrison
    }
}

// ---------------------------------------------------------------------------
// 盤の計算
// ---------------------------------------------------------------------------

/// K-01 初期配置の置き順の席。
pub fn placer(players: usize, index: u8) -> Seat {
    let i = index as usize;
    if i < players {
        Seat::from_index(i)
    } else {
        Seat::from_index((2 * players).saturating_sub(i + 1).min(players - 1))
    }
}

/// その席の盤の街道・野営地・宿場町の数。
pub fn pieces_on_board<V: Visible + ?Sized>(v: &V, seat: Seat) -> (usize, usize, usize) {
    let trails = v.edges().iter().filter(|e| **e == Some(seat)).count();
    let mut camps = 0;
    let mut towns = 0;
    for b in v.vertices().iter().flatten() {
        if b.owner == seat {
            match b.kind {
                BuildingKind::Camp => camps += 1,
                BuildingKind::Town => towns += 1,
            }
        }
    }
    (trails, camps, towns)
}

/// 手元の街道。
pub fn trails_left<V: Visible + ?Sized>(v: &V, seat: Seat) -> usize {
    TRAIL_PIECES.saturating_sub(pieces_on_board(v, seat).0)
}

/// K-20 公開の得点。
pub fn public_vp<V: Visible + ?Sized>(v: &V, seat: Seat) -> u8 {
    let (_, s, c) = pieces_on_board(v, seat);
    let mut vp = s + 2 * c;
    if v.route() == Some(seat) {
        vp += 2;
    }
    if v.garrison() == Some(seat) {
        vp += 2;
    }
    vp as u8
}

/// K-34 距離の規則(頂点に建物がなく、隣の頂点のどれにも建物がない)。
pub fn distance_ok(vertices: &[Option<Building>; VERTICES], v: usize) -> bool {
    vertices[v].is_none()
        && geometry().neighbors[v]
            .iter()
            .all(|&n| vertices[n].is_none())
}

/// K-33 街道がつながるか(席 s、辺 e)。
pub fn trail_connects(
    vertices: &[Option<Building>; VERTICES],
    edges: &[Option<Seat>; EDGES],
    seat: Seat,
    e: usize,
) -> bool {
    let g = geometry();
    let (a, b) = g.ends[e];
    [a, b].iter().any(|&x| match vertices[x] {
        Some(bld) => bld.owner == seat,
        None => g.vertex_edges[x]
            .iter()
            .any(|&f| f != e && edges[f] == Some(seat)),
    })
}

/// 通常の街道(K-33)を置ける辺が 1 つでもあるか。
pub fn any_trail_spot<V: Visible + ?Sized>(v: &V, seat: Seat) -> bool {
    (0..EDGES).any(|e| v.edges()[e].is_none() && trail_connects(v.vertices(), v.edges(), seat, e))
}

/// K-30 街道の長さ。
pub fn trail_length(
    vertices: &[Option<Building>; VERTICES],
    edges: &[Option<Seat>; EDGES],
    seat: Seat,
) -> u8 {
    let g = geometry();
    // 通り抜けられない頂点: s 以外の建物
    let blocked = |x: usize| vertices[x].is_some_and(|b| b.owner != seat);
    fn walk(
        x: usize,
        used: u128,
        len: u8,
        seat: Seat,
        edges: &[Option<Seat>; EDGES],
        blocked: &dyn Fn(usize) -> bool,
    ) -> u8 {
        let mut best = len;
        if blocked(x) {
            return best;
        }
        for &f in &geometry().vertex_edges[x] {
            if edges[f] != Some(seat) || used & (1u128 << f) != 0 {
                continue;
            }
            let (a, b) = geometry().ends[f];
            let y = if a == x { b } else { a };
            best = best.max(walk(y, used | (1u128 << f), len + 1, seat, edges, blocked));
        }
        best
    }
    let mut best = 0;
    for e in 0..EDGES {
        if edges[e] != Some(seat) {
            continue;
        }
        let (a, b) = g.ends[e];
        let used = 1u128 << e;
        best = best
            .max(walk(b, used, 1, seat, edges, &blocked))
            .max(walk(a, used, 1, seat, edges, &blocked));
    }
    best
}

/// K-31 隊商路の判定(今の持ち主 `holder` から、新しい持ち主を求める)。
pub fn route_holder<V: Visible + ?Sized>(v: &V, holder: Option<Seat>) -> Option<Seat> {
    let lengths: Vec<u8> = (0..v.players())
        .map(|i| trail_length(v.vertices(), v.edges(), Seat::from_index(i)))
        .collect();
    let m = lengths.iter().copied().max().unwrap_or(0);
    if let Some(h) = holder {
        let lh = lengths.get(h.index()).copied().unwrap_or(0);
        if lh >= ROUTE_MIN && lh == m {
            return Some(h);
        }
    }
    let top: Vec<usize> = (0..lengths.len()).filter(|&i| lengths[i] == m).collect();
    if m >= ROUTE_MIN && top.len() == 1 {
        return Some(Seat::from_index(top[0]));
    }
    None
}

/// K-04 市場の交易の比率。
pub fn ratio<V: Visible + ?Sized>(v: &V, seat: Seat, give: Resource) -> u8 {
    let mut best = 4;
    for (i, b) in v.vertices().iter().enumerate() {
        if b.is_some_and(|b| b.owner == seat) {
            match v.board().market_at(i) {
                Some(Market::Only(r)) if r == give => best = best.min(2),
                Some(Market::Any) => best = best.min(3),
                _ => {}
            }
        }
    }
    best
}

/// 奪える相手(R-035): at に接する頂点に建物を持ち、手札が 1 枚以上ある、手番の席以外の席(席の順)。
pub fn raid_targets<V: Visible + ?Sized>(v: &V, seat: Seat, hex: usize) -> Vec<Seat> {
    let mut out: Vec<Seat> = Vec::new();
    for &x in &geometry().corners[hex] {
        if let Some(b) = v.vertices()[x] {
            if b.owner != seat && v.hand_count(b.owner) >= 1 && !out.contains(&b.owner) {
                out.push(b.owner);
            }
        }
    }
    out.sort();
    out
}

// ---------------------------------------------------------------------------
// 受理の検査(表の順に、最初に当てはまった理由)
// ---------------------------------------------------------------------------

type Check = Result<(), Ignore>;

fn base<V: Visible + ?Sized>(v: &V, seat: Seat) -> Check {
    if matches!(v.phase(), Phase::Over { .. }) {
        return Err(Ignore::GameOver);
    }
    if seat.index() >= v.players() {
        return Err(Ignore::NoSuchSeat);
    }
    Ok(())
}

fn turn<V: Visible + ?Sized>(v: &V, seat: Seat) -> Check {
    if seat != v.current() {
        return Err(Ignore::NotYourTurn);
    }
    Ok(())
}

fn have(hand: Option<Bundle>, need: &Bundle) -> Check {
    match hand {
        Some(h) if !h.contains(need) => Err(Ignore::NotEnough),
        _ => Ok(()),
    }
}

/// `setup`(R-010)。
pub fn setup<V: Visible + ?Sized>(v: &V, seat: Seat, config: &Config) -> Check {
    base(v, seat)?;
    let fresh = matches!(
        v.phase(),
        Phase::Setup {
            index: 0,
            camped: None
        }
    );
    if !fresh {
        return Err(Ignore::AlreadyStarted);
    }
    if !config.is_valid() {
        return Err(Ignore::BadSetup);
    }
    Ok(())
}

/// `camp`(R-020 / R-050)。
pub fn camp<V: Visible + ?Sized>(v: &V, seat: Seat, at: VertexId) -> Check {
    base(v, seat)?;
    let in_setup = match v.phase() {
        Phase::Setup { index, camped } => {
            if camped.is_some() {
                return Err(Ignore::WrongPhase);
            }
            if seat != placer(v.players(), *index) {
                return Err(Ignore::NotYourTurn);
            }
            true
        }
        Phase::Main => {
            turn(v, seat)?;
            false
        }
        _ => return Err(Ignore::WrongPhase),
    };
    let x = at.index().ok_or(Ignore::NoSuchPlace)?;
    if v.vertices()[x].is_some() {
        return Err(Ignore::Occupied);
    }
    if !distance_ok(v.vertices(), x) {
        return Err(Ignore::TooClose);
    }
    if in_setup {
        return Ok(());
    }
    let touches = geometry().vertex_edges[x]
        .iter()
        .any(|&e| v.edges()[e] == Some(seat));
    if !touches {
        return Err(Ignore::NotConnected);
    }
    if pieces_on_board(v, seat).1 >= CAMP_PIECES {
        return Err(Ignore::NoPieces);
    }
    have(v.hand(seat), &cost::CAMP)
}

/// `trail`(R-021 / R-051 / R-073)。
pub fn trail<V: Visible + ?Sized>(v: &V, seat: Seat, at: EdgeId) -> Check {
    base(v, seat)?;
    let setup_from = match v.phase() {
        Phase::Setup { index, camped } => {
            let Some(s) = camped else {
                return Err(Ignore::WrongPhase);
            };
            if seat != placer(v.players(), *index) {
                return Err(Ignore::NotYourTurn);
            }
            Some(*s)
        }
        Phase::Main | Phase::FreeTrails { .. } => {
            turn(v, seat)?;
            None
        }
        _ => return Err(Ignore::WrongPhase),
    };
    let e = at.index().ok_or(Ignore::NoSuchPlace)?;
    if v.edges()[e].is_some() {
        return Err(Ignore::Occupied);
    }
    if let Some(camped) = setup_from {
        let (a, b) = geometry().ends[e];
        let s = camped.index().unwrap_or(usize::MAX);
        if a != s && b != s {
            return Err(Ignore::NotConnected);
        }
        return Ok(());
    }
    if !trail_connects(v.vertices(), v.edges(), seat, e) {
        return Err(Ignore::NotConnected);
    }
    if trails_left(v, seat) == 0 {
        return Err(Ignore::NoPieces);
    }
    if matches!(v.phase(), Phase::Main) {
        have(v.hand(seat), &cost::TRAIL)?;
    }
    Ok(())
}

/// `town`(R-052)。
pub fn town<V: Visible + ?Sized>(v: &V, seat: Seat, at: VertexId) -> Check {
    base(v, seat)?;
    if !matches!(v.phase(), Phase::Main) {
        return Err(Ignore::WrongPhase);
    }
    turn(v, seat)?;
    let x = at.index().ok_or(Ignore::NoSuchPlace)?;
    let mine = v.vertices()[x].is_some_and(|b| b.owner == seat && b.kind == BuildingKind::Camp);
    if !mine {
        return Err(Ignore::NotYourCamp);
    }
    if pieces_on_board(v, seat).2 >= TOWN_PIECES {
        return Err(Ignore::NoPieces);
    }
    have(v.hand(seat), &cost::TOWN)
}

/// `buy`(R-053)。
pub fn buy<V: Visible + ?Sized>(v: &V, seat: Seat) -> Check {
    base(v, seat)?;
    if !matches!(v.phase(), Phase::Main) {
        return Err(Ignore::WrongPhase);
    }
    turn(v, seat)?;
    have(v.hand(seat), &cost::PLAN)?;
    if v.deck_len() == 0 {
        return Err(Ignore::DeckEmpty);
    }
    Ok(())
}

/// `roll`(R-030)。
pub fn roll<V: Visible + ?Sized>(v: &V, seat: Seat) -> Check {
    base(v, seat)?;
    if !matches!(v.phase(), Phase::BeforeRoll) {
        return Err(Ignore::WrongPhase);
    }
    turn(v, seat)
}

/// `discard`(R-033)。
pub fn discard<V: Visible + ?Sized>(v: &V, seat: Seat, cards: Bundle) -> Check {
    base(v, seat)?;
    let Phase::Discard { pending, owed } = v.phase() else {
        return Err(Ignore::WrongPhase);
    };
    if !pending.contains(seat) {
        return Err(Ignore::NotWaiting);
    }
    have(v.hand(seat), &cards)?;
    if cards.total() != owed[seat.index()] as u32 {
        return Err(Ignore::WrongCount);
    }
    Ok(())
}

/// `raid`(R-035)。
pub fn raid<V: Visible + ?Sized>(v: &V, seat: Seat, at: HexId, victim: super::Victim) -> Check {
    base(v, seat)?;
    if !matches!(v.phase(), Phase::Storm { .. }) {
        return Err(Ignore::WrongPhase);
    }
    turn(v, seat)?;
    let h = at.index().ok_or(Ignore::NoSuchPlace)?;
    if at == v.storm() {
        return Err(Ignore::SameHex);
    }
    let targets = raid_targets(v, seat, h);
    let ok = match victim {
        super::Victim::Nobody => targets.is_empty(),
        super::Victim::Seat(s) => targets.contains(&s),
    };
    if !ok {
        return Err(Ignore::BadVictim);
    }
    Ok(())
}

/// 計画カードの共通の条件(5.5)。判定の順は 4 章の表の順(NoCard → AlreadyPlayed)。
pub fn plan<V: Visible + ?Sized>(v: &V, seat: Seat, kind: PlanKind) -> Check {
    base(v, seat)?;
    if !matches!(v.phase(), Phase::BeforeRoll | Phase::Main) {
        return Err(Ignore::WrongPhase);
    }
    turn(v, seat)?;
    if let Some(ready) = v.ready(seat) {
        if !ready.contains(&kind) {
            return Err(Ignore::NoCard);
        }
    }
    if v.plan_played() {
        return Err(Ignore::AlreadyPlayed);
    }
    Ok(())
}

/// `plenty`(R-074)。
pub fn plenty<V: Visible + ?Sized>(v: &V, seat: Seat, cards: Bundle) -> Check {
    plan(v, seat, PlanKind::Plenty)?;
    if cards.total() != 2 {
        return Err(Ignore::WrongCount);
    }
    if !v.bank().contains(&cards) {
        return Err(Ignore::BankEmpty);
    }
    Ok(())
}

/// `offer`(R-060)。
pub fn offer<V: Visible + ?Sized>(v: &V, seat: Seat, give: Bundle, get: Bundle) -> Check {
    base(v, seat)?;
    if !matches!(v.phase(), Phase::Main) {
        return Err(Ignore::WrongPhase);
    }
    turn(v, seat)?;
    have(v.hand(seat), &give)?;
    if give.is_empty() || get.is_empty() || give.overlaps(&get) {
        return Err(Ignore::BadTrade);
    }
    if v.offers() >= MAX_OFFERS {
        return Err(Ignore::TooManyOffers);
    }
    Ok(())
}

/// `accept` / `reject`(R-061)。
pub fn answer<V: Visible + ?Sized>(v: &V, seat: Seat, accept: bool) -> Check {
    base(v, seat)?;
    let Phase::Trade { offer } = v.phase() else {
        return Err(Ignore::WrongPhase);
    };
    if seat == v.current() {
        return Err(Ignore::NotYourTurn);
    }
    if offer.answers[seat.index()] != Answer::Pending {
        return Err(Ignore::NotWaiting);
    }
    if accept {
        have(v.hand(seat), &offer.get)?;
    }
    Ok(())
}

/// `deal`(R-062)。
pub fn deal<V: Visible + ?Sized>(v: &V, seat: Seat, partner: Seat) -> Check {
    base(v, seat)?;
    if partner.index() >= v.players() {
        return Err(Ignore::NoSuchSeat);
    }
    let Phase::Trade { offer } = v.phase() else {
        return Err(Ignore::WrongPhase);
    };
    turn(v, seat)?;
    have(v.hand(seat), &offer.give)?;
    // 相手の手札は、受けたかを確かめてから見る(表の順のままだと、受けていない相手の手札が
    // NotEnough / NotAccepted の違いから漏れる。受けた相手は R-061 で get を持つことを確かめ済み)
    if offer.answers[partner.index()] != Answer::Accepted {
        return Err(Ignore::NotAccepted);
    }
    have(v.hand(partner), &offer.get)
}

/// `withdraw`(R-064)。
pub fn withdraw<V: Visible + ?Sized>(v: &V, seat: Seat) -> Check {
    base(v, seat)?;
    if !matches!(v.phase(), Phase::Trade { .. }) {
        return Err(Ignore::WrongPhase);
    }
    turn(v, seat)
}

/// `bank`(R-065)。
pub fn bank<V: Visible + ?Sized>(v: &V, seat: Seat, give: Resource, get: Resource) -> Check {
    base(v, seat)?;
    if !matches!(v.phase(), Phase::Main) {
        return Err(Ignore::WrongPhase);
    }
    turn(v, seat)?;
    have(v.hand(seat), &Bundle::of(give, ratio(v, seat, give)))?;
    if v.bank().get(get) == 0 {
        return Err(Ignore::BankEmpty);
    }
    if give == get {
        return Err(Ignore::BadTrade);
    }
    Ok(())
}

/// `pass`(R-080)。
pub fn pass<V: Visible + ?Sized>(v: &V, seat: Seat) -> Check {
    base(v, seat)?;
    if !matches!(v.phase(), Phase::Main) {
        return Err(Ignore::WrongPhase);
    }
    turn(v, seat)
}
