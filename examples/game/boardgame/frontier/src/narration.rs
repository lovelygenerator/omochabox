//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。
//!
//! 表示は `RefereeText` の1つ。見る人ごとの伏せ方はルールの側(`Visibility for Rules`)が決め、
//! 外周(台本のログ・CLI の `--as spectator` / `--as p1`〜`p4`)が伏せた形のイベントをここへ渡す。
//! ここは伏せた形(`card: None` など)の文言も出す。`show` は `NarrateAs::state_as` で役割ごとに出す。

use crate::frontier::rules::Rules;
use crate::frontier::{
    view, BuildingKind, CloseReason, Event, Game, Ignore, Phase, PlanKind, Role, Seat, Terrain,
    Title, View,
};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::{Narrate, NarrateAs};

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
/// 観戦者・席の視点は `--as spectator` / `--as p1`〜`p4`(付けなければ審判)。
pub const ENTRIES: &[Entry] = &[Entry::with_roles::<RefereeText>("frontier")];

fn ignore(r: Ignore) -> &'static str {
    match r {
        Ignore::GameOver => "決着した後",
        Ignore::NoSuchSeat => "その席はない",
        Ignore::AlreadyStarted => "もう配置を始めている",
        Ignore::BadSetup => "設定が範囲の外",
        Ignore::WrongPhase => "今の局面では受け付けない",
        Ignore::NotYourTurn => "手番ではない",
        Ignore::NotWaiting => "待っていない",
        Ignore::NoSuchPlace => "その場所はない",
        Ignore::Occupied => "もう置いてある",
        Ignore::TooClose => "隣に建物がある",
        Ignore::NotConnected => "つながっていない",
        Ignore::NotYourCamp => "自分の野営地ではない",
        Ignore::NoPieces => "駒が残っていない",
        Ignore::NotEnough => "資源が足りない",
        Ignore::DeckEmpty => "山札が空",
        Ignore::NoCard => "使える計画カードがない",
        Ignore::AlreadyPlayed => "この手番はもう計画カードを使った",
        Ignore::WrongCount => "枚数が違う",
        Ignore::BankEmpty => "銀行に足りない",
        Ignore::SameHex => "砂嵐は今のタイルに置けない",
        Ignore::BadVictim => "奪う相手が違う",
        Ignore::BadTrade => "交易の条件が誤り",
        Ignore::TooManyOffers => "この手番の申し出が上限",
        Ignore::NotAccepted => "相手が受けていない",
        Ignore::BadDice => "目が 1〜6 の外",
    }
}

fn title(t: Title) -> &'static str {
    match t {
        Title::TradeRoute => "隊商路",
        Title::Garrison => "守備隊",
    }
}

fn who(s: Option<Seat>) -> String {
    s.map_or("なし".to_string(), |s| s.to_string())
}

/// 文言。伏せた形(`None`)のイベントは伏せた文言にする。
fn text(event: &Event) -> String {
    use Event::*;
    match event {
        Configured {
            players,
            seed,
            layout,
            target,
            max_turns,
        } => {
            let limit = if *max_turns == 0 {
                "上限なし".to_string()
            } else {
                format!("{max_turns}手番まで")
            };
            match seed {
                Some(seed) => {
                    format!(
                        "卓を設定: {players}人 シード{seed} 盤 {layout} 目標 {target}点 {limit}"
                    )
                }
                None => format!("卓を設定: {players}人 盤 {layout} 目標 {target}点 {limit}"),
            }
        }
        Camped { seat, at } => format!("{seat} が {at} に野営地"),
        StartingResources { seat, cards } => format!("{seat} が最初の資源 {cards}"),
        TrailBuilt { seat, at, free } => {
            let f = if *free { "(費用なし)" } else { "" };
            format!("{seat} が {at} に街道{f}")
        }
        SetupEnded => "初期配置を終えた".to_string(),
        TurnStarted { turn, seat } => format!("手番 {turn} {seat}"),
        Rolled { seat, a, b, sum } => format!("{seat} のサイコロ {a}+{b}={sum}"),
        Produced { seat, cards } => format!("{seat} が生産 {cards}"),
        Shortage { resource, owed } => {
            format!("銀行の {resource} が足りず配らない(割り当て {owed} 枚)")
        }
        DiscardRequired { seat, count } => format!("{seat} は {count} 枚捨てる"),
        Discarded { seat, cards } => format!("{seat} が捨てた {cards}"),
        StormMoved { seat, at } => format!("{seat} が砂嵐を {at} へ"),
        Stole {
            thief,
            victim,
            card: Some(card),
        } => format!("{thief} が {victim} から {card} を奪った"),
        Stole {
            thief,
            victim,
            card: None,
        } => format!("{thief} が {victim} から 1 枚奪った"),
        TownBuilt { seat, at } => format!("{seat} が {at} を宿場町に"),
        Bought {
            seat,
            kind: Some(kind),
        } => format!("{seat} が計画カード {kind} を買った"),
        Bought { seat, kind: None } => format!("{seat} が計画カードを 1 枚買った"),
        Offered { seat, give, get } => format!("{seat} の申し出: {give} を渡し {get} が欲しい"),
        Answered { seat, accept } => {
            let a = if *accept { "受けた" } else { "断った" };
            format!("{seat} が{a}")
        }
        Traded {
            seat,
            partner,
            give,
            get,
        } => format!("{seat} と {partner} の交易: {seat} が {give} を渡し {get} を受け取った"),
        OfferClosed { seat, reason } => {
            let r = match reason {
                CloseReason::Withdrawn => "取り下げ",
                CloseReason::AllRejected => "全員が断った",
            };
            format!("{seat} の申し出を閉じた({r})")
        }
        BankTraded {
            seat,
            give,
            count,
            get,
        } => format!("{seat} の市場の交易: {give} {count} 枚 → {get} 1 枚"),
        GuardPlayed { seat, guards } => format!("{seat} が衛兵を使った(計 {guards})"),
        PavingPlayed { seat } => format!("{seat} が敷石を使った"),
        FreeTrailsEnded { seat, placed } => format!("{seat} の敷石の街道を終えた({placed} 本)"),
        PlentyPlayed { seat, cards } => format!("{seat} が豊作で {cards}"),
        Hoarded {
            seat,
            resource,
            taken,
        } => {
            let list: Vec<String> = taken.iter().map(|(s, n)| format!("{s} {n}")).collect();
            format!("{seat} が {resource} を買い占め: {}", list.join(" / "))
        }
        TitleChanged {
            title: t,
            from,
            to,
            size,
        } => format!("{}: {} → {}({size})", title(*t), who(*from), who(*to)),
        TurnEnded { seat, turn } => format!("{seat} が手番 {turn} を終えた"),
        Revealed { seat, monuments } => format!("{seat} の記念碑 {monuments} 枚を公開"),
        Won { seat, vp } => format!("{seat} の勝ち({vp} 点)"),
        Finished { result, ranking } => format!("決着: {result} 順位 {ranking}"),
        Ignored { seat, reason } => {
            let w = seat.map_or(String::new(), |s| format!("{s} "));
            format!("(無視: {w}{})", ignore(*reason))
        }
        Granted { seat, cards } => format!("[仕込み] {seat} に {cards}"),
        Rigged { a, b } => format!("[仕込み] 次の目 {a}+{b}"),
        Stacked { kind } => format!("[仕込み] 山札の先頭を {kind} に"),
    }
}

// ---------------------------------------------------------------------------
// show
// ---------------------------------------------------------------------------

fn terrain(t: Terrain) -> &'static str {
    match t {
        Terrain::SaltPan => "塩",
        Terrain::Grove => "香",
        Terrain::Weavers => "織",
        Terrain::Oasis => "泉",
        Terrain::Mine => "銅",
        Terrain::Dunes => "砂",
    }
}

fn phase_name(p: &Phase) -> String {
    match p {
        Phase::Setup { index, camped } => match camped {
            None => format!("Setup {index} 野営地"),
            Some(v) => format!("Setup {index} 街道({v} から)"),
        },
        Phase::BeforeRoll => "BeforeRoll".to_string(),
        Phase::Discard { pending, owed } => {
            let list: Vec<String> = pending
                .seats()
                .iter()
                .map(|s| format!("{s} {}枚", owed[s.index()]))
                .collect();
            format!("Discard 待ち {}", list.join(" "))
        }
        Phase::Storm { .. } => "Storm".to_string(),
        Phase::Main => "Main".to_string(),
        Phase::Trade { offer } => {
            let list: Vec<String> = offer
                .answers
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != offer.from.index())
                .map(|(i, a)| format!("{} {a:?}", Seat::from_index(i)))
                .collect();
            format!(
                "Trade {} を渡し {} が欲しい / {}",
                offer.give,
                offer.get,
                list.join(" ")
            )
        }
        Phase::FreeTrails { left, .. } => format!("FreeTrails 残り {left}"),
        Phase::Over { result } => format!("Over {result}"),
    }
}

/// 10 章の地図(砂嵐のタイルに * を付ける)。
fn map_lines(v: &View) -> Vec<String> {
    let rows: [(usize, std::ops::Range<usize>); 5] =
        [(8, 0..3), (4, 3..7), (0, 7..12), (3, 12..16), (7, 16..19)];
    rows.iter()
        .map(|(indent, range)| {
            let cells: Vec<String> = range
                .clone()
                .map(|h| {
                    let t = v.board.terrain[h];
                    let n = if t == Terrain::Dunes {
                        "--".to_string()
                    } else {
                        format!("{:>2}", v.board.number[h])
                    };
                    let star = if v.storm.index() == Some(h) { "*" } else { " " };
                    format!("{:>3} {}{n}{star}", format!("h{}", h + 1), terrain(t))
                })
                .collect();
            format!("{}{}", " ".repeat(*indent), cells.join("  "))
        })
        .collect()
}

fn plan_list(list: &[PlanKind]) -> String {
    list.iter()
        .map(|k| k.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn state_lines(v: &View) -> Vec<String> {
    let mut lines = vec![format!(
        "手番 {} {}({})  砂嵐 {}  銀行 {}  山札 {}",
        v.turn,
        v.current,
        phase_name(&v.phase),
        v.storm,
        v.bank,
        v.deck_len
    )];
    lines.push("盤:".to_string());
    lines.extend(map_lines(v));
    let mut buildings = Vec::new();
    for (x, vertex) in v.vertices.iter().enumerate() {
        if let Some(b) = vertex {
            let k = match b.kind {
                BuildingKind::Camp => "営",
                BuildingKind::Town => "宿",
            };
            buildings.push(format!("v{} {}{k}", x + 1, b.owner));
        }
    }
    let b = if buildings.is_empty() {
        "なし".to_string()
    } else {
        buildings.join(" / ")
    };
    lines.push(format!("建物: {b}"));
    let mut trails = Vec::new();
    for i in 0..v.seats.len() {
        let seat = Seat::from_index(i);
        let list: Vec<String> = (0..v.edges.len())
            .filter(|&e| v.edges[e] == Some(seat))
            .map(|e| format!("e{}", e + 1))
            .collect();
        if !list.is_empty() {
            trails.push(format!("{seat} {}", list.join(" ")));
        }
    }
    let r = if trails.is_empty() {
        "なし".to_string()
    } else {
        trails.join(" / ")
    };
    lines.push(format!("街道:   {r}"));
    for (i, s) in v.seats.iter().enumerate() {
        let seat = Seat::from_index(i);
        let points = match s.vp {
            Some(vp) => format!("{vp}点(公開 {})", s.public_vp),
            None => format!("公開 {}点", s.public_vp),
        };
        let hand = match s.hand {
            Some(h) => format!("{h}({}枚)", s.hand_count),
            None => format!("{}枚", s.hand_count),
        };
        let plans = match (&s.ready, &s.fresh) {
            (Some(r), Some(f)) => {
                let mut parts = Vec::new();
                if !r.is_empty() {
                    parts.push(format!("{}(使える)", plan_list(r)));
                }
                if !f.is_empty() {
                    parts.push(format!("{}(今の手番)", plan_list(f)));
                }
                if parts.is_empty() {
                    "なし".to_string()
                } else {
                    parts.join(" / ")
                }
            }
            _ => format!("使える {}枚 / 今の手番 {}枚", s.ready_count, s.fresh_count),
        };
        let monuments = match s.monuments {
            Some(m) if s.ready.is_none() => format!("  記念碑 {m}"),
            _ => String::new(),
        };
        lines.push(format!(
            "{seat}  {points}  手札 {hand}  計画 {plans}  衛兵 {}  街道 {}{monuments}",
            s.guards, s.trail_length
        ));
    }
    lines.push(format!(
        "称号: 隊商路 {} / 守備隊 {}",
        who(v.route),
        who(v.garrison)
    ));
    if let Some(deck) = &v.deck {
        lines.push(format!("山札の並び: {}", plan_list(deck)));
    }
    if let Some((a, b)) = v.rigged {
        lines.push(format!("次の目(仕込み): {a}+{b}"));
    }
    lines
}

// ---------------------------------------------------------------------------
// 表示の型
// ---------------------------------------------------------------------------

/// 表示(`frontier`)。`Narrate` は審判の `show`、`NarrateAs` は役割から見た `show`。
pub struct RefereeText;

impl Narrate for RefereeText {
    type Rules = Rules;
    const STEP: &'static str = "手番";

    fn event(event: &Event) -> String {
        text(event)
    }

    fn state(state: &Game) -> Vec<String> {
        state_lines(&view(state, None))
    }
}

impl NarrateAs for RefereeText {
    /// 観戦者と席の `show`。人数の外の席は「pN その席はない」。
    fn state_as(state: &Game, role: &Role) -> Vec<String> {
        match role {
            Role::Seat(s) if s.index() >= state.players() => vec![format!("{s} その席はない")],
            _ => state_lines(&view(state, Some(*role))),
        }
    }
}
