//! 建設を優先する遊び手(`Builder`)。ルールではなく、ルールの外から1つの席を動かす純粋な関数。
//! テスト(`tests/common` の包み)と画面(`view/` の相手役)が使う。自分の見え方(`View`)だけを読み、
//! 受理の検査はルールと同じ関数(`check::*`・`choices`)を使う(検査を写さない)。
//!
//! 考え方: 目標(宿場町 → 野営地 → 街道 → 計画カード)を1つ決め、足りない資源を交易で埋め、建てられるものから建てる。
//! 迷ったら盤の数字の出やすさ(K-01 の目の確率)の高い場所を選ぶ。

use omochabox::Arg;

use crate::frontier::board::{geometry, VERTICES};
use crate::frontier::check::{self, distance_ok};
use crate::frontier::cost;
use crate::frontier::rules::Command;
use crate::frontier::{
    choices, Building, BuildingKind, Bundle, HexId, Phase, PlanKind, Resource, Seat, Victim, View,
    Visible,
};

/// 目の出やすさ(2 と 12 は 1、6 と 8 は 5。7 と 0 は 0)。
fn pips(number: u8) -> u32 {
    match number {
        2..=6 => u32::from(number) - 1,
        8..=12 => 13 - u32::from(number),
        _ => 0,
    }
}

/// 頂点の値: 接するタイルの出やすさの和に、資源の種類の多さと市場を少し足す。砂嵐のいるタイルは数えない。
fn vertex_value(v: &View, x: usize) -> u32 {
    let mut total = 0;
    let mut kinds = 0u8;
    for &h in &geometry().vertex_hexes[x] {
        if HexId::from_index(h) == v.storm {
            continue;
        }
        if let Some(r) = v.board.terrain[h].resource() {
            total += pips(v.board.number[h]);
            kinds |= 1 << r.index();
        }
    }
    total * 2 + kinds.count_ones() + u32::from(v.board.market_at(x).is_some())
}

/// 野営地を置ける空いた頂点(距離の規則を満たす)。
fn open_spot(v: &View, x: usize) -> bool {
    v.vertices[x].is_none() && distance_ok(&v.vertices, x)
}

/// 自分の街道か建物から、街道を足さずに野営地を置ける頂点。
fn reachable_spots(v: &View, me: Seat) -> Vec<usize> {
    let g = geometry();
    (0..VERTICES)
        .filter(|&x| open_spot(v, x) && g.vertex_edges[x].iter().any(|&e| v.edges[e] == Some(me)))
        .collect()
}

/// 街道の値: 先の頂点(自分のものでない側)に置ける場所があればその値、さらに1つ先も少し見る。
fn trail_value(v: &View, me: Seat, e: usize) -> u32 {
    let g = geometry();
    let (a, b) = g.ends[e];
    let mut best = 0;
    for x in [a, b] {
        if open_spot(v, x) {
            best = best.max(vertex_value(v, x) * 2);
        }
        for &f in &g.vertex_edges[x] {
            if f == e || v.edges[f].is_some() {
                continue;
            }
            let (c, d) = g.ends[f];
            for y in [c, d] {
                if y != x && open_spot(v, y) {
                    best = best.max(vertex_value(v, y));
                }
            }
        }
    }
    // 他人の建物の先へは伸ばさない
    if [a, b]
        .iter()
        .any(|&x| v.vertices[x].is_some_and(|bld| bld.owner != me))
    {
        best /= 2;
    }
    best
}

/// 今の目標の費用。
fn goal(v: &View, me: Seat) -> Bundle {
    let own_camps = v
        .vertices
        .iter()
        .flatten()
        .any(|b| b.owner == me && b.kind == BuildingKind::Camp);
    let (_, camps, towns) = check::pieces_on_board(v, me);
    if own_camps
        && towns < 4
        && v.seats[me.index()]
            .hand
            .is_some_and(|h| h.get(Resource::Copper) >= 1)
    {
        cost::TOWN
    } else if !reachable_spots(v, me).is_empty() && camps < 5 {
        cost::CAMP
    } else if check::trails_left(v, me) > 0 {
        cost::TRAIL
    } else {
        cost::PLAN
    }
}

/// 目標に足りない資源。
fn missing(hand: Bundle, goal: Bundle) -> Bundle {
    let mut out = Bundle::EMPTY;
    for r in Resource::ALL {
        let need = goal.get(*r).saturating_sub(hand.get(*r));
        out.add(*r, need);
    }
    out
}

/// 目標に使わない余り。
fn surplus(hand: Bundle, goal: Bundle) -> Bundle {
    let mut out = Bundle::EMPTY;
    for r in Resource::ALL {
        out.add(*r, hand.get(*r).saturating_sub(goal.get(*r)));
    }
    out
}

/// 建設を優先する遊び手。状態を持たない(同じ見え方なら同じ手)。
pub struct Builder;

impl Builder {
    /// `me` の次の手(今 `me` が出すものがなければ `None`)。
    pub fn decide(v: &View, me: Seat) -> Option<Command> {
        let hand = v.seats.get(me.index())?.hand?;
        let options = choices(v, me);
        let pick = |f: &dyn Fn(&Command) -> Option<u32>| {
            options
                .iter()
                .filter_map(|c| f(c).map(|s| (s, c)))
                // 同点は先に並んだもの(頂点・辺の番号の小さいもの)
                .fold(None::<(u32, &Command)>, |best, (s, c)| match best {
                    Some((b, _)) if b >= s => best,
                    _ => Some((s, c)),
                })
                .map(|(_, c)| c.clone())
        };
        let idx = |x: crate::frontier::VertexId| x.index().unwrap_or(0);

        match &v.phase {
            Phase::Over { .. } => None,
            Phase::Setup { .. } => pick(&|c| match c {
                Command::Camp { at, .. } => Some(vertex_value(v, idx(*at)) + 1000),
                Command::Trail { at, .. } => Some(trail_value(v, me, at.index().unwrap_or(0))),
                _ => None,
            }),
            Phase::Discard { owed, .. } => {
                let n = owed[me.index()];
                (n > 0).then(|| Command::Discard {
                    seat: me,
                    cards: discard(hand, goal(v, me), n),
                })
            }
            Phase::Storm { .. } => pick(&|c| match c {
                Command::Raid { at, victim, .. } => Some(raid_value(v, me, *at, *victim)),
                _ => None,
            }),
            Phase::FreeTrails { .. } => pick(&|c| match c {
                Command::Trail { at, .. } => Some(trail_value(v, me, at.index().unwrap_or(0)) + 1),
                _ => None,
            }),
            Phase::Trade { offer } => {
                if offer.from == me {
                    // 受けた席がいれば成立させる(席の順で最初)
                    return options
                        .iter()
                        .find(|c| matches!(c, Command::Deal { .. }))
                        .cloned();
                }
                let g = goal(v, me);
                let good = surplus(hand, g).contains(&offer.get)
                    && Resource::ALL
                        .iter()
                        .any(|r| offer.give.get(*r) > 0 && missing(hand, g).get(*r) > 0);
                let c = if good {
                    Command::Accept { seat: me }
                } else {
                    Command::Reject { seat: me }
                };
                options.contains(&c).then_some(c)
            }
            Phase::BeforeRoll => {
                // 自分の場所に砂嵐がいれば衛兵で追い払う
                let blocked = geometry().corners[v.storm.index().unwrap_or(0)]
                    .iter()
                    .any(|&x| v.vertices[x].is_some_and(|b| b.owner == me));
                let guard = Command::Guard { seat: me };
                if blocked && options.contains(&guard) {
                    return Some(guard);
                }
                options
                    .iter()
                    .find(|c| matches!(c, Command::Roll { .. }))
                    .cloned()
            }
            Phase::Main => Some(Self::main(v, me, hand, &options)),
        }
    }

    /// 手番の中の手: 建てる → 計画カードを使う → 交易で目標を埋める → 買う → 終える。
    fn main(v: &View, me: Seat, hand: Bundle, options: &[Command]) -> Command {
        let best = |f: &dyn Fn(&Command) -> Option<u32>| {
            options
                .iter()
                .filter_map(|c| f(c).map(|s| (s, c)))
                .fold(None::<(u32, &Command)>, |best, (s, c)| match best {
                    Some((b, _)) if b >= s => best,
                    _ => Some((s, c)),
                })
                .map(|(_, c)| c.clone())
        };
        // 1. 宿場町・野営地
        if let Some(c) = best(&|c| match c {
            Command::Town { at, .. } => Some(vertex_value(v, at.index().unwrap_or(0)) + 100),
            Command::Camp { at, .. } => Some(vertex_value(v, at.index().unwrap_or(0))),
            _ => None,
        }) {
            return c;
        }
        let g = goal(v, me);
        // 2. 目標が街道か、置ける場所がないなら街道
        if g == cost::TRAIL || (g == cost::CAMP && reachable_spots(v, me).is_empty()) {
            if let Some(c) = best(&|c| match c {
                Command::Trail { at, .. } => {
                    let s = trail_value(v, me, at.index().unwrap_or(0));
                    (s > 0).then_some(s)
                }
                _ => None,
            }) {
                return c;
            }
        }
        // 3. 計画カード(1手番に1枚)
        let plan = |kind: PlanKind| check::plan(v, me, kind).is_ok();
        let need = missing(hand, g);
        if plan(PlanKind::Plenty) && need.total() > 0 {
            let mut cards = Bundle::EMPTY;
            for r in need
                .cards()
                .into_iter()
                .chain(Resource::ALL.iter().copied())
            {
                if cards.total() < 2 && v.bank.get(r) > cards.get(r) {
                    cards.add(r, 1);
                }
            }
            if check::plenty(v, me, cards).is_ok() {
                return Command::Plenty { seat: me, cards };
            }
        }
        if plan(PlanKind::Paving) && check::any_trail_spot(v, me) && check::trails_left(v, me) >= 2
        {
            return Command::Paving { seat: me };
        }
        if plan(PlanKind::Hoard) {
            if let Some(r) = need.cards().first() {
                return Command::Hoard {
                    seat: me,
                    resource: *r,
                };
            }
        }
        // 4. 銀行・市場: 余りから、足りない資源を1枚
        let spare = surplus(hand, g);
        for want in need.cards() {
            for give in Resource::ALL {
                let ratio = check::ratio(v, me, *give);
                let c = Command::Bank {
                    seat: me,
                    give: *give,
                    get: want,
                };
                if *give != want && spare.get(*give) >= ratio && options.contains(&c) {
                    return c;
                }
            }
        }
        // 5. 申し出: 1手番に1回、余り1枚と足りない1枚
        if v.offers == 0 {
            if let (Some(want), Some(give)) = (need.cards().first(), spare.cards().first()) {
                let (give, get) = (Bundle::of(*give, 1), Bundle::of(*want, 1));
                if check::offer(v, me, give, get).is_ok() {
                    return Command::Offer {
                        seat: me,
                        give,
                        get,
                    };
                }
            }
        }
        // 6. 計画カードを買う(目標が遠く、余りで買えるとき)
        let buy = Command::Buy { seat: me };
        if options.contains(&buy) && (g == cost::PLAN || surplus(hand, g).contains(&cost::PLAN)) {
            return buy;
        }
        Command::Pass { seat: me }
    }
}

/// 捨てる札: 目標に使わない余りの多い資源から、`n` 枚。
fn discard(hand: Bundle, goal: Bundle, n: u8) -> Bundle {
    let mut left = hand;
    let mut out = Bundle::EMPTY;
    for _ in 0..n {
        let spare = surplus(left, goal);
        let pool = if spare.total() > 0 { spare } else { left };
        let r = Resource::ALL
            .iter()
            .copied()
            .max_by_key(|r| (pool.get(*r), std::cmp::Reverse(r.index())))
            .unwrap_or(Resource::Salt);
        left.take(r, 1);
        out.add(r, 1);
    }
    out
}

/// 砂嵐の置き場所の値: 相手の建物(宿場町は2)× 出やすさ。自分の建物のあるタイルは避ける。奪える相手がいれば足す。
fn raid_value(v: &View, me: Seat, at: HexId, victim: Victim) -> u32 {
    let h = at.index().unwrap_or(0);
    let mut score = 0;
    for &x in &geometry().corners[h] {
        if let Some(Building { owner, kind }) = v.vertices[x] {
            if owner == me {
                return 0;
            }
            let w = if kind == BuildingKind::Town { 2 } else { 1 };
            score += w * pips(v.board.number[h]) * 10;
        }
    }
    if let Victim::Seat(s) = victim {
        score += v.hand_count(s) + 5;
    }
    score + 1
}
