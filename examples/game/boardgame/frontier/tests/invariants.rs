//! 不変条件(SPEC 11 章 I-01〜I-13)を、固定シードの遊び手の操作列で確かめる。
//!
//! 遊び手は `waiting_for(state)` から 1 席を無作為に選び(複数を待つときの順序を散らす)、
//! その席の `view` と `choices` だけを読んで選ぶ。山札・乱数・他人の手札は読まない。

mod common;

use common::start;

use game_boardgame_frontier::frontier::check::{self, route_holder};
use game_boardgame_frontier::frontier::rules::{Command, Rules};
use game_boardgame_frontier::frontier::{
    choices, geometry, standings, unshuffled_deck, view, waiting_for, Answer, BuildingKind, Bundle,
    EdgeId, Event, Game, HexId, Ignore, Layout, Phase, PlanKind, Resource, Role, Seat, SeatSummary,
    VertexId, Victim, View, CAMP_PIECES, DECK_SIZE, EDGES, GARRISON_MIN, ROUTE_MIN, TOWN_PIECES,
    TRAIL_PIECES,
};
use omochabox::Arg;
use omochabox::RuleSet;
use omochabox_runtime::testing::{Coverage, Fuzz, FuzzRun, Policy, Rng};

// ---------------------------------------------------------------------------
// 遊び手
// ---------------------------------------------------------------------------

fn seat_any(rng: &mut Rng) -> Seat {
    Seat::ALL[rng.index(4)]
}

fn resource_any(rng: &mut Rng) -> Resource {
    Resource::ALL[rng.index(5)]
}

/// 無作為な組(0〜3 種類、各 1〜3 枚。空も出る)。
fn bundle_any(rng: &mut Rng) -> Bundle {
    let mut b = Bundle::EMPTY;
    for _ in 0..rng.index(4) {
        b.add(resource_any(rng), rng.range(1, 3) as u8);
    }
    b
}

/// 手札から n 枚を無作為に組む。
fn from_hand(rng: &mut Rng, hand: Bundle, n: u32) -> Bundle {
    let mut left = hand;
    let mut out = Bundle::EMPTY;
    for _ in 0..n {
        let cards = left.cards();
        if cards.is_empty() {
            break;
        }
        let r = cards[rng.index(cards.len())];
        left.take(r, 1);
        out.add(r, 1);
    }
    out
}

/// 無効かもしれない操作(席・コマンド・番号を無作為に選ぶ。`Ignored` を起こすため)。
/// 半分は待つ席に出させる(局面の奥の理由まで届かせるため)。
fn invalid(rng: &mut Rng, waiting: &[Seat]) -> Command {
    let seat = if !waiting.is_empty() && rng.chance(1, 2) {
        waiting[rng.index(waiting.len())]
    } else {
        seat_any(rng)
    };
    let v = VertexId(rng.range(1, 60) as u32);
    let e = EdgeId(rng.range(1, 80) as u32);
    let h = HexId(rng.range(1, 21) as u32);
    let victim = if rng.chance(1, 3) {
        Victim::Nobody
    } else {
        Victim::Seat(seat_any(rng))
    };
    match rng.below(19) {
        0 => Command::Setup {
            seat,
            players: rng.range(1, 5) as u8,
            seed: rng.next_u64(),
            layout: Layout::Fixed,
            target: rng.range(2, 21) as u8,
            max_turns: if rng.chance(1, 4) { 20_000 } else { 50 },
        },
        1 => Command::Camp { seat, at: v },
        2 => Command::Trail { seat, at: e },
        3 => Command::Town { seat, at: v },
        4 => Command::Buy { seat },
        5 => Command::Roll { seat },
        6 => Command::Discard {
            seat,
            cards: bundle_any(rng),
        },
        7 => Command::Raid {
            seat,
            at: h,
            victim,
        },
        8 => Command::Guard { seat },
        9 => Command::Paving { seat },
        10 => Command::Plenty {
            seat,
            cards: bundle_any(rng),
        },
        11 => Command::Hoard {
            seat,
            resource: resource_any(rng),
        },
        12 => Command::Offer {
            seat,
            give: bundle_any(rng),
            get: bundle_any(rng),
        },
        13 => Command::Accept { seat },
        14 => Command::Reject { seat },
        15 => Command::Deal {
            seat,
            partner: seat_any(rng),
        },
        16 => Command::Withdraw { seat },
        17 => Command::Bank {
            seat,
            give: resource_any(rng),
            get: resource_any(rng),
        },
        _ => Command::Pass { seat },
    }
}

/// 仕込み(1%)。
fn staging(rng: &mut Rng) -> Command {
    match rng.below(3) {
        0 => Command::Grant {
            seat: seat_any(rng),
            cards: bundle_any(rng),
        },
        1 => Command::Rig {
            a: rng.range(0, 7) as u8,
            b: rng.range(1, 6) as u8,
        },
        _ => Command::Stack {
            kind: PlanKind::ALL[rng.index(5)],
        },
    }
}

/// 重み(11 章)。
fn weight(c: &Command) -> u64 {
    match c {
        Command::Camp { .. } | Command::Town { .. } | Command::Trail { .. } => 40,
        Command::Buy { .. } => 10,
        Command::Guard { .. } | Command::Paving { .. } | Command::Hoard { .. } => 10,
        Command::Plenty { .. } => 10,
        Command::Bank { .. } => 10,
        Command::Offer { .. } => 5,
        Command::Pass { .. } => 15,
        Command::Accept { .. } => 30,
        Command::Reject { .. } => 70,
        Command::Deal { .. } => 80,
        Command::Withdraw { .. } => 20,
        _ => 100,
    }
}

/// 種類(同じ種類の候補の中では一様に選ぶ)。
fn category(c: &Command) -> u8 {
    match c {
        Command::Camp { .. } | Command::Town { .. } | Command::Trail { .. } => 0,
        Command::Guard { .. }
        | Command::Paving { .. }
        | Command::Hoard { .. }
        | Command::Plenty { .. } => 1,
        Command::Bank { .. } => 2,
        _ => 3 + (c.name().len() as u8), // それ以外はコマンドごと
    }
}

/// 遊び手の 1 手: 見え方と選べる操作だけを読む。
fn play(rng: &mut Rng, v: &View, me: Seat) -> Option<Command> {
    let own = &v.seats[me.index()];
    let hand = own.hand.unwrap_or_default();
    if let Phase::Discard { owed, .. } = &v.phase {
        let cards = from_hand(rng, hand, owed[me.index()] as u32);
        return Some(Command::Discard { seat: me, cards });
    }
    let mut options = choices(v, me);
    // 豊作: 銀行から 2 枚を組む(受理の検査と同じ関数で確かめる)
    let cards = from_hand(rng, v.bank, 2);
    if check::plenty(v, me, cards).is_ok() {
        options.push(Command::Plenty { seat: me, cards });
    }
    // 申し出: 手札から 1〜2 枚、受け取るのは渡さない資源から 1〜2 枚
    if matches!(v.phase, Phase::Main) && v.current == me && hand.total() > 0 {
        let n = rng.range(1, 2) as u32;
        let give = from_hand(rng, hand, n);
        let mut get = Bundle::EMPTY;
        for _ in 0..rng.range(1, 2) {
            let r = resource_any(rng);
            if give.get(r) == 0 {
                get.add(r, 1);
            }
        }
        if check::offer(v, me, give, get).is_ok() {
            options.push(Command::Offer {
                seat: me,
                give,
                get,
            });
        }
    }
    if options.is_empty() {
        return None;
    }
    // 種類ごとの重みで種類を選び、その中から一様に選ぶ
    let mut cats: Vec<(u8, u64)> = Vec::new();
    for c in &options {
        let k = category(c);
        if !cats.iter().any(|(x, _)| *x == k) {
            cats.push((k, weight(c)));
        }
    }
    let total: u64 = cats.iter().map(|(_, w)| w).sum();
    let mut pick = rng.below(total);
    let mut chosen = cats[0].0;
    for (k, w) in &cats {
        if pick < *w {
            chosen = *k;
            break;
        }
        pick -= w;
    }
    let pool: Vec<&Command> = options.iter().filter(|c| category(c) == chosen).collect();
    Some(pool[rng.index(pool.len())].clone())
}

/// 全員が同じ遊び手(11 章)。
#[derive(Default)]
struct Camper {
    first: bool,
}

impl Policy<Rules> for Camper {
    fn reset(&mut self) {
        self.first = false;
    }

    fn choose(&mut self, rng: &mut Rng, state: &Game) -> Option<Command> {
        let first = !self.first;
        self.first = true;
        if first && rng.chance(1, 2) {
            return Some(Command::Setup {
                seat: seat_any(rng),
                players: rng.range(2, 4) as u8,
                seed: rng.next_u64(),
                layout: if rng.chance(1, 2) {
                    Layout::Fixed
                } else {
                    Layout::Random
                },
                target: 10,
                max_turns: 200,
            });
        }
        if rng.chance(1, 100) {
            return Some(staging(rng));
        }
        let waiting = waiting_for(state);
        if rng.chance(5, 100) {
            return Some(invalid(rng, &waiting));
        }
        if waiting.is_empty() {
            return None;
        }
        let me = waiting[rng.index(waiting.len())];
        play(rng, &view(state, Some(Role::Seat(me))), me)
    }
}

/// 遊び手だけ(無効な操作・仕込み・設定なし)。決着に届くかの計測用。
#[derive(Default)]
struct Plain;

impl Policy<Rules> for Plain {
    fn choose(&mut self, rng: &mut Rng, state: &Game) -> Option<Command> {
        let waiting = waiting_for(state);
        let me = *waiting.get(rng.index(waiting.len().max(1)))?;
        play(rng, &view(state, Some(Role::Seat(me))), me)
    }
}

// ---------------------------------------------------------------------------
// 不変条件
// ---------------------------------------------------------------------------

fn seats_of(g: &Game) -> Vec<Seat> {
    (0..g.players()).map(Seat::from_index).collect()
}

fn check(before: &Game, after: &Game, events: &[Event]) -> Result<(), String> {
    let g = after;
    let seats = seats_of(g);
    let over = matches!(g.phase, Phase::Over { .. });

    // I-01 資源の保存
    for r in Resource::ALL {
        let total: u32 =
            g.bank.get(*r) as u32 + g.seats.iter().map(|s| s.hand.get(*r) as u32).sum::<u32>();
        if total != 20 {
            return Err(format!("I-01: {r} の合計 {total} ≠ 20"));
        }
    }

    // I-02 計画カードの保存(種類ごと)
    let mut all: Vec<PlanKind> = g.deck.clone();
    for s in &g.seats {
        all.extend(s.ready.iter().copied());
        all.extend(s.fresh.iter().copied());
        for _ in 0..s.guards {
            all.push(PlanKind::Guard);
        }
    }
    all.extend(g.spent.iter().copied());
    if all.len() != DECK_SIZE {
        return Err(format!("I-02: 計画カードが {} 枚", all.len()));
    }
    all.sort();
    let mut want = unshuffled_deck();
    want.sort();
    if all != want {
        return Err(format!("I-02: 種類ごとの枚数が違う {all:?}"));
    }
    if g.spent
        .iter()
        .any(|k| matches!(k, PlanKind::Guard | PlanKind::Monument))
    {
        return Err("I-02: 衛兵・記念碑が捨て札にある".into());
    }

    // I-03 駒
    for s in &seats {
        let (trails, camps, towns) = check::pieces_on_board(g, *s);
        if trails > TRAIL_PIECES || camps > CAMP_PIECES || towns > TOWN_PIECES {
            return Err(format!("I-03: {s} の駒 街道{trails} 開{camps} 都{towns}"));
        }
    }
    if g.edges.iter().flatten().any(|s| s.index() >= g.players())
        || g.vertices
            .iter()
            .flatten()
            .any(|b| b.owner.index() >= g.players())
    {
        return Err("I-03: 人数の外の席の駒".into());
    }

    // I-04 距離の規則
    let geo = geometry();
    for (v, b) in g.vertices.iter().enumerate() {
        if b.is_some() && geo.neighbors[v].iter().any(|&n| g.vertices[n].is_some()) {
            return Err(format!("I-04: v{} の隣に建物", v + 1));
        }
    }

    // I-05 街道のつながり: 各連結成分がその席の建物を含む
    for s in &seats {
        let mut seen = [false; EDGES];
        for start in 0..EDGES {
            if g.edges[start] != Some(*s) || seen[start] {
                continue;
            }
            let mut stack = vec![start];
            seen[start] = true;
            let mut has_building = false;
            while let Some(e) = stack.pop() {
                let (a, b) = geo.ends[e];
                for x in [a, b] {
                    if g.vertices[x].is_some_and(|bld| bld.owner == *s) {
                        has_building = true;
                    }
                    for &f in &geo.vertex_edges[x] {
                        if g.edges[f] == Some(*s) && !seen[f] {
                            seen[f] = true;
                            stack.push(f);
                        }
                    }
                }
            }
            if !has_building {
                return Err(format!(
                    "I-05: {s} の街道 e{} の成分に建物がない",
                    start + 1
                ));
            }
        }
    }

    // I-06 称号
    if route_holder(g, g.route) != g.route {
        return Err(format!("I-06: 隊商路 {:?} が K-31 の結果と違う", g.route));
    }
    let lengths: Vec<u8> = seats.iter().map(|s| g.trail_length(*s)).collect();
    let max_len = lengths.iter().copied().max().unwrap_or(0);
    match g.route {
        Some(h) => {
            let l = lengths[h.index()];
            if l < ROUTE_MIN || l != max_len {
                return Err(format!("I-06: 隊商路 {h} の街道 {l}(最長 {max_len})"));
            }
        }
        None => {
            if max_len >= ROUTE_MIN && lengths.iter().filter(|l| **l == max_len).count() == 1 {
                return Err("I-06: 単独最長の席がいるのに持ち主なし".into());
            }
        }
    }
    let guards: Vec<u8> = g.seats.iter().map(|s| s.guards).collect();
    match g.garrison {
        Some(h) => {
            let k = guards[h.index()];
            if k < GARRISON_MIN || guards.iter().any(|x| *x > k) {
                return Err(format!("I-06: 守備隊 {h} の衛兵 {k} {guards:?}"));
            }
        }
        None => {
            if guards.iter().any(|k| *k >= GARRISON_MIN) {
                return Err(format!(
                    "I-06: 衛兵 3 枚以上の席がいるのに持ち主なし {guards:?}"
                ));
            }
        }
    }

    // I-07 得点
    for s in &seats {
        let mut vp = 0u8;
        for b in g.vertices.iter().flatten().filter(|b| b.owner == *s) {
            vp += match b.kind {
                BuildingKind::Camp => 1,
                BuildingKind::Town => 2,
            };
        }
        if g.route == Some(*s) {
            vp += 2;
        }
        if g.garrison == Some(*s) {
            vp += 2;
        }
        if check::public_vp(g, *s) != vp {
            return Err(format!("I-07: {s} の公開の得点"));
        }
    }
    if !over && g.vp(g.current) >= g.config.target {
        return Err(format!(
            "I-07: 手番の {} が目標点なのに決着していない",
            g.current
        ));
    }

    // I-08 局面
    match &g.phase {
        Phase::Discard { pending, owed } => {
            if pending.is_empty() {
                return Err("I-08: Discard の pending が空".into());
            }
            for s in &seats {
                if owed[s.index()] as u32 > g.seat(*s).hand.total() {
                    return Err(format!("I-08: {s} の owed > 手札"));
                }
                if pending.contains(*s) && owed[s.index()] == 0 {
                    return Err(format!("I-08: {s} が pending なのに owed 0"));
                }
            }
        }
        Phase::Trade { offer } => {
            if !g.seat(g.current).hand.contains(&offer.give) {
                return Err("I-08: 申し出の give が手札にない".into());
            }
            if offer.from != g.current || offer.answers[g.current.index()] != Answer::Rejected {
                return Err("I-08: 申し出の席".into());
            }
        }
        Phase::FreeTrails { left, .. } if !(1..=2).contains(left) => {
            return Err(format!("I-08: FreeTrails の left {left}"));
        }
        _ => {}
    }
    if g.plan_played && !before.plan_played && !over {
        let played = events.iter().any(|e| {
            matches!(
                e,
                Event::GuardPlayed { .. }
                    | Event::PavingPlayed { .. }
                    | Event::PlentyPlayed { .. }
                    | Event::Hoarded { .. }
            )
        });
        if !played {
            return Err("I-08: plan_played になったのに計画カードを使っていない".into());
        }
    }
    if g.offers > 3 {
        return Err(format!("I-08: 申し出 {} 回", g.offers));
    }

    // I-09 待つ席
    let waiting = waiting_for(g);
    let status = Rules::status(g);
    let awaiting = status.is_awaiting();
    if awaiting != !waiting.is_empty() || awaiting == over {
        return Err(format!("I-09: {status:?} 待つ席 {waiting:?}"));
    }
    // Status の待つ役割は waiting_for と同じ
    let names: Vec<String> = waiting.iter().map(|s| s.to_string()).collect();
    if awaiting && status.awaiting_roles() != names.as_slice() {
        return Err(format!(
            "I-09: Status の待つ役割 {status:?} と waiting_for {waiting:?} が違う"
        ));
    }
    if waiting.windows(2).any(|w| w[0] >= w[1]) {
        return Err("I-09: 待つ席が昇順でない".into());
    }
    match &g.phase {
        Phase::Setup { .. } if waiting.len() != 1 => return Err("I-09: Setup の待つ席".into()),
        Phase::Discard { pending, .. } if waiting != pending.seats() => {
            return Err("I-09: Discard の待つ席".into())
        }
        Phase::Trade { offer } => {
            let mut want = vec![g.current];
            for s in &seats {
                if offer.answers[s.index()] == Answer::Pending {
                    want.push(*s);
                }
            }
            want.sort();
            if waiting != want {
                return Err("I-09: Trade の待つ席".into());
            }
        }
        _ => {}
    }

    // I-10 見え方
    check_views(g)?;
    check_event_scopes(g, events)?;

    // I-11 砂嵐・盤
    if g.storm.index().is_none() {
        return Err("I-11: 砂嵐のタイルが範囲の外".into());
    }
    let configured = events.iter().any(|e| matches!(e, Event::Configured { .. }));
    if !configured && before.board != g.board {
        return Err("I-11: 盤が変わった".into());
    }

    // I-12 決着
    if let Phase::Over { result } = &g.phase {
        check_result(g, result, events)?;
    } else if standings(g).is_some() {
        return Err("I-12: 決着の前に順位表がある".into());
    }

    // I-13 手番
    let in_setup = matches!(g.phase, Phase::Setup { .. });
    if in_setup != (g.turn == 0) {
        return Err(format!("I-13: 局面 {:?} で turn {}", g.phase, g.turn));
    }
    if g.config.max_turns > 0 && g.turn > g.config.max_turns {
        return Err(format!("I-13: turn {} > 上限", g.turn));
    }
    for s in &seats {
        if *s != g.current && !g.seat(*s).fresh.is_empty() {
            return Err(format!("I-13: 手番でない {s} の fresh が空でない"));
        }
    }
    Ok(())
}

fn check_views(g: &Game) -> Result<(), String> {
    let over = matches!(g.phase, Phase::Over { .. });
    let spectator = view(g, Some(Role::Spectator));
    if spectator.deck.is_some() || spectator.rigged.is_some() {
        return Err("I-10: 観戦者に山札の並び・仕込みが見える".into());
    }
    for (i, s) in spectator.seats.iter().enumerate() {
        if s.hand.is_some() || s.ready.is_some() || s.fresh.is_some() {
            return Err(format!(
                "I-10: 観戦者に p{} の手札・計画カードが見える",
                i + 1
            ));
        }
        if !over && (s.vp.is_some() || s.monuments.is_some()) {
            return Err(format!(
                "I-10: 決着の前に観戦者に p{} の記念碑が見える",
                i + 1
            ));
        }
    }
    let text = format!("{:?}", spectator.seats);
    // 語として比べる(Debug が台本の名前 `guard` になり、項目名 `guards` と部分一致するため)
    let words: Vec<&str> = text
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .collect();
    for k in PlanKind::ALL {
        if words.contains(&format!("{k:?}").as_str()) {
            return Err(format!("I-10: 観戦者の席の表記に {k:?}"));
        }
    }
    for me in seats_of(g) {
        let mine = view(g, Some(Role::Seat(me)));
        for (i, s) in mine.seats.iter().enumerate() {
            if i != me.index() && *s != spectator.seats[i] {
                return Err(format!("I-10: {me} に p{} の伏せた値が見える", i + 1));
            }
        }
        let own: &SeatSummary = &mine.seats[me.index()];
        if own.hand != Some(g.seat(me).hand) || own.vp != Some(g.vp(me)) {
            return Err(format!("I-10: {me} に自分の手札・得点が見えない"));
        }
        let mut rest = mine.clone();
        rest.viewer = Some(Role::Spectator);
        rest.seats = spectator.seats.clone();
        if rest != spectator {
            return Err(format!("I-10: {me} の見え方が席の外で観戦者と違う"));
        }
    }
    Ok(())
}

/// I-10 見え方(出来事): ルールは伏せる値を `Some` で出し、`event_scope` が伏せた形
/// (`None`)を、全部を見る役割(と審判)以外のすべての役割(観戦者・人数の内外の全席)に渡す。
/// 伏せた形は、伏せる項目のほかは元の値と同じ。
fn check_event_scopes(g: &Game, events: &[Event]) -> Result<(), String> {
    use game_boardgame_frontier::frontier::Role;
    use omochabox::{Scope, Seen, Visibility};
    let mut roles = vec![Role::Spectator];
    roles.extend(Seat::ALL.iter().map(|s| Role::Seat(*s)));
    let listed = Rules::roles(g);
    if listed.len() != g.players() + 1 || listed.iter().any(|r| !roles.contains(r)) {
        return Err(format!("I-10: 役割の一覧 {listed:?}"));
    }
    for e in events {
        // 全部を見る役割(`None` は全員)と、伏せた形
        let (full, masked): (Option<Vec<Role>>, Option<Event>) = match e {
            Event::Stole {
                thief,
                victim,
                card,
            } => {
                if card.is_none() {
                    return Err("I-10: ルールが奪った札を伏せて出した".into());
                }
                (
                    Some(vec![Role::Seat(*thief), Role::Seat(*victim)]),
                    Some(Event::Stole {
                        thief: *thief,
                        victim: *victim,
                        card: None,
                    }),
                )
            }
            Event::Bought { seat, kind } => {
                if kind.is_none() {
                    return Err("I-10: ルールが買った札を伏せて出した".into());
                }
                (
                    Some(vec![Role::Seat(*seat)]),
                    Some(Event::Bought {
                        seat: *seat,
                        kind: None,
                    }),
                )
            }
            Event::Configured { seed, .. } => {
                if seed.is_none() {
                    return Err("I-10: ルールがシードを伏せて出した".into());
                }
                let mut m = e.clone();
                if let Event::Configured { seed, .. } = &mut m {
                    *seed = None;
                }
                (Some(Vec::new()), Some(m))
            }
            Event::Ignored { seat, .. } => (Some(seat.map(Role::Seat).into_iter().collect()), None),
            Event::Granted { .. } | Event::Rigged { .. } | Event::Stacked { .. } => {
                (Some(Vec::new()), None)
            }
            _ => (None, None),
        };
        let scope = Rules::event_scope(e);
        if scope.clone().seen_by(None) != Seen::Same {
            return Err(format!("I-10: 審判に {e:?} が見えない"));
        }
        for role in &roles {
            let want = match &full {
                Some(full) if !full.contains(role) => match &masked {
                    Some(m) => Seen::Other(m.clone()),
                    None => Seen::Hidden,
                },
                _ => Seen::Same,
            };
            let got = scope.clone().seen_by(Some(role));
            if got != want {
                return Err(format!("I-10: {role} から見た {e:?} が {got:?}"));
            }
        }
        if matches!(scope, Scope::All) != full.is_none() {
            return Err(format!("I-10: {e:?} の見え方 {scope:?}"));
        }
    }
    Ok(())
}

fn check_result(g: &Game, result: &str, events: &[Event]) -> Result<(), String> {
    let winner = result.strip_suffix("_win").map(|w| w.parse::<Seat>());
    match &winner {
        Some(Ok(_)) => {}
        None if result == "timeout" => {}
        _ => return Err(format!("I-12: ラベル {result}")),
    }
    let st = standings(g).ok_or("I-12: Over なのに順位表がない")?;
    if st.result != result {
        return Err("I-12: 順位表のラベル".into());
    }
    let mut flat: Vec<Seat> = st.ranking.iter().flatten().copied().collect();
    flat.sort();
    if flat != seats_of(g) {
        return Err(format!(
            "I-12: ranking に全席が1回ずつ現れない {:?}",
            st.ranking
        ));
    }
    let mut groups = st.ranking.iter();
    if let Some(Ok(w)) = winner {
        let first = groups.next().ok_or("I-12: 先頭がない")?;
        if first != &vec![w] || g.vp(w) < g.config.target {
            return Err(format!("I-12: 勝者 {w} が単独の先頭でない・目標点未満"));
        }
    }
    let mut last: Option<u8> = None;
    for group in groups {
        let vp = g.vp(group[0]);
        if group.iter().any(|s| g.vp(*s) != vp) || group.windows(2).any(|w| w[0] >= w[1]) {
            return Err("I-12: 同じ組の vp・席の順".into());
        }
        if last.is_some_and(|l| l <= vp) {
            return Err("I-12: vp の降順でない".into());
        }
        last = Some(vp);
    }
    // metrics の名前の順
    let names: Vec<&str> = st.metrics.iter().map(|(n, _)| n.as_str()).collect();
    let n = g.players();
    if names.len() != 2 * n + 1
        || names[0] != "vp_p1"
        || names[n] != "public_vp_p1"
        || names[2 * n] != "turns"
    {
        return Err(format!("I-12: metrics {names:?}"));
    }
    // Finished イベントの文字列と一致(決着したコマンドのとき)
    for e in events {
        if let Event::Finished { result: r, ranking } = e {
            if r != result || *ranking != st.ranking_text() {
                return Err(format!(
                    "I-12: Finished {r} {ranking} ≠ {}",
                    st.ranking_text()
                ));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// テスト
// ---------------------------------------------------------------------------

fn fuzz(players: u8) -> Fuzz<'static, Rules> {
    Fuzz::from_start(start(players))
        .seeds(1..=50)
        .steps(20_000)
        .no_steps()
        .policy(Camper::default())
        .stop_on_finished()
        .check(check)
}

fn ignored_label(e: &Event) -> Option<String> {
    match e {
        Event::Ignored { reason, .. } => Some(format!("{reason:?}")),
        _ => None,
    }
}

fn count(runs: &[FuzzRun<Rules>], f: impl Fn(&Event) -> bool) -> usize {
    runs.iter().flat_map(|r| &r.events).filter(|e| f(e)).count()
}

#[test]
fn 不変条件が人数ごとの全シードで成り立ち_全コマンドと無視の理由が出る() {
    let mut cover = Coverage::<Rules>::new().labeler(ignored_label);
    let mut all = Vec::new();
    for players in 2..=4 {
        let runs = fuzz(players).run();
        assert_eq!(runs.len(), 50);
        let finished = runs.iter().filter(|r| r.result().is_some()).count();
        let wins = runs
            .iter()
            .filter(|r| r.result().is_some_and(|f| f.ends_with("_win")))
            .count();
        let turns: u32 = runs.iter().map(|r| r.state.turn).max().unwrap_or(0);
        println!("{players}人: 決着 {finished}/50 勝利 {wins} 最長 {turns} 手番");
        assert!(
            finished >= 45,
            "{players}人: 決着したシードが少ない {finished}"
        );
        cover.add_runs(&runs);
        all.extend(runs);
    }
    cover.assert_all_commands();
    let labels: Vec<String> = Ignore::ALL.iter().map(|r| format!("{r:?}")).collect();
    let labels: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
    for l in &labels {
        println!("{l}: {}", cover.label_count(l));
    }
    // 出来事の記録
    let stole = count(&all, |e| matches!(e, Event::Stole { .. }));
    let traded = count(&all, |e| matches!(e, Event::Traded { .. }));
    let titles = count(&all, |e| matches!(e, Event::TitleChanged { .. }));
    let shortage = count(&all, |e| matches!(e, Event::Shortage { .. }));
    let hoard = count(&all, |e| matches!(e, Event::Hoarded { .. }));
    println!("奪い {stole} 交易 {traded} 称号 {titles} 不足 {shortage} 買い占め {hoard}");
    assert!(stole > 0 && traded > 0 && titles > 0 && hoard > 0);
    // 局面の奥の理由(GameOver・BadSetup・DeckEmpty・AlreadyPlayed・SameHex・TooManyOffers など)は
    // 遊び手ではまれなので、tests/ignored.rs で決まった局面から全部を出す
    cover.assert_labels(&[
        "NoSuchSeat",
        "AlreadyStarted",
        "WrongPhase",
        "NotYourTurn",
        "NoSuchPlace",
        "Occupied",
        "TooClose",
        "NotConnected",
        "NotYourCamp",
        "NotEnough",
        "NoCard",
        "BadTrade",
        "BadDice",
    ]);
}

/// 建設を優先する遊び手(`bot::Builder`)だけの卓は、無効な操作をせず、上限の手番の前に決着する。
#[test]
fn 建設を優先する遊び手だけの卓は無効な操作をせず決着する() {
    for players in 2..=4u8 {
        let runs = Fuzz::<Rules>::from_start(start(players))
            .seeds(1..=5)
            .steps(20_000)
            .no_steps()
            .policy(common::Builders)
            .stop_on_finished()
            .check(check)
            .run();
        for r in &runs {
            assert!(
                r.result().is_some_and(|f| f.ends_with("_win")),
                "{players}人 シード {}: {:?}",
                r.seed,
                r.result()
            );
            assert!(
                !r.events.iter().any(|e| matches!(e, Event::Ignored { .. })),
                "{players}人 シード {}: 遊び手が無効な操作をした",
                r.seed
            );
        }
    }
}

#[test]
fn 全員が同じ遊び手で上限の手番の前に勝利に届くシードがある() {
    let runs = Fuzz::<Rules>::from_start(start(4))
        .seeds(1..=20)
        .steps(20_000)
        .no_steps()
        .policy(Plain)
        .stop_on_finished()
        .determinism(false)
        .check(check)
        .run();
    let wins: Vec<u32> = runs
        .iter()
        .filter(|r| r.result().is_some_and(|f| f.ends_with("_win")))
        .map(|r| r.state.turn)
        .collect();
    println!("勝利 {}/20 手番 {wins:?}", wins.len());
    assert!(!wins.is_empty(), "上限の前に勝利したシードがない");
}

// ---------------------------------------------------------------------------
// 計測(U-09・U-04)。`cargo test --release -p game-boardgame-frontier --test invariants 計測 -- --ignored --nocapture`
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicU64, Ordering};

/// 申し出の上限(3 回)が効いた判断点の数: 手番の席の Main で、申し出が 3 回済み、手札がある。
static CAP_BINDING: AtomicU64 = AtomicU64::new(0);
/// 手番の席の Main で、手札があり申し出がまだ打てる判断点の数。
static OFFER_OPEN: AtomicU64 = AtomicU64::new(0);
/// そのうち遊び手が Offer を選んだ数。
static OFFER_PICKED: AtomicU64 = AtomicU64::new(0);

/// `Plain` を包み、上限が効いた判断点を数える。
#[derive(Default)]
struct Counting(Plain);

impl Policy<Rules> for Counting {
    fn choose(&mut self, rng: &mut Rng, state: &Game) -> Option<Command> {
        let c = self.0.choose(rng, state);
        if matches!(state.phase, Phase::Main) {
            let me = state.current;
            if state.seats[me.index()].hand.total() > 0 {
                if state.offers >= 3 {
                    CAP_BINDING.fetch_add(1, Ordering::Relaxed);
                } else if c
                    .as_ref()
                    .is_some_and(|c| matches!(c, Command::Offer { seat, .. } if *seat == me))
                {
                    OFFER_PICKED.fetch_add(1, Ordering::Relaxed);
                    OFFER_OPEN.fetch_add(1, Ordering::Relaxed);
                } else if c
                    .as_ref()
                    .is_some_and(|c| !matches!(c, Command::Offer { .. }))
                {
                    OFFER_OPEN.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        c
    }
}

#[test]
#[ignore]
fn 計測_遊び手の勝利の割合と申し出の回数() {
    for players in 2..=4u8 {
        CAP_BINDING.store(0, Ordering::Relaxed);
        OFFER_OPEN.store(0, Ordering::Relaxed);
        OFFER_PICKED.store(0, Ordering::Relaxed);
        let runs = Fuzz::<Rules>::from_start(start(players))
            .seeds(1..=200)
            .steps(20_000)
            .no_steps()
            .policy(Counting::default())
            .stop_on_finished()
            .determinism(false)
            .check(check)
            .run();
        let wins = runs
            .iter()
            .filter(|r| r.result().is_some_and(|f| f.ends_with("_win")))
            .count();
        let timeouts = runs
            .iter()
            .filter(|r| r.result() == Some("timeout"))
            .count();
        // 1 手番あたりの申し出の回数の分布(手番の始まりから次の始まりまで)
        let mut dist = [0u64; 5];
        let mut too_many = 0u64;
        for r in &runs {
            let mut n: Option<usize> = None;
            for e in &r.events {
                match e {
                    Event::TurnStarted { .. } => {
                        if let Some(n) = n {
                            dist[n.min(4)] += 1;
                        }
                        n = Some(0);
                    }
                    Event::Offered { .. } => {
                        if let Some(n) = n.as_mut() {
                            *n += 1;
                        }
                    }
                    Event::Ignored { reason, .. } if format!("{reason:?}") == "TooManyOffers" => {
                        too_many += 1
                    }
                    _ => {}
                }
            }
            if let Some(n) = n {
                dist[n.min(4)] += 1;
            }
        }
        let turns: u64 = dist.iter().sum();
        println!(
            "{players}人: 200 シード 勝利 {wins} timeout {timeouts} / 手番 {turns} 申し出 0,1,2,3,4+ 回 = {dist:?} \
             TooManyOffers {too_many} / 上限が効いた判断点 {} 申し出を打てた判断点 {} うち Offer を選んだ {}",
            CAP_BINDING.load(Ordering::Relaxed),
            OFFER_OPEN.load(Ordering::Relaxed),
            OFFER_PICKED.load(Ordering::Relaxed),
        );
    }
}
