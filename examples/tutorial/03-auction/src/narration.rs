//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。
//! 伏せた形(`amount: None`・`seed: None`)の文言も出す。`show` は `NarrateAs::state_as` で役割ごとに出す。

use crate::auction::rules::Rules;
use crate::auction::{view, Auction, Event, Ignore, Phase, Role, View};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::{Narrate, NarrateAs};

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
/// 席・観戦者の視点は `--as p1`〜`p5` / `--as spectator`(付けなければ審判)。
pub const ENTRIES: &[Entry] = &[Entry::with_roles::<AuctionText>("auction")];

/// 封をした入札の競りの表示。`Narrate` は審判の `show`、`NarrateAs` は役割から見た `show`。
pub struct AuctionText;

fn ignore(r: Ignore) -> &'static str {
    match r {
        Ignore::NotStarted => "まだ始めていない",
        Ignore::AlreadyStarted => "もう始めている",
        Ignore::Finished => "もう終わった",
        Ignore::BadPlayers => "人数は 3〜5",
        Ignore::NoSuchSeat => "その席はない",
        Ignore::AlreadyBid => "この品にはもう入札した",
        Ignore::NotEnoughCoins => "所持金が足りない",
    }
}

impl Narrate for AuctionText {
    type Rules = Rules;
    const STEP: &'static str = "品";

    fn event(e: &Event) -> String {
        match e {
            Event::Started {
                players,
                seed: Some(seed),
            } => format!("開始: {players}人 シード {seed}"),
            Event::Started {
                players,
                seed: None,
            } => format!("開始: {players}人"),
            Event::LotShown { round, estimate } => format!("{round}品目: 見積もり {estimate}"),
            Event::Bid {
                seat,
                amount: Some(a),
            } => format!("{seat} が {a} で入札した"),
            Event::Bid { seat, amount: None } => format!("{seat} が入札した"),
            Event::Sold { round, seat, price } => {
                format!("{round}品目は {seat} が {price} で落札")
            }
            Event::Appraised { seat, value } => format!("{seat} の品の値打ちは {value}"),
            Event::Unsold { round } => format!("{round}品目は流れた"),
            Event::Finished { totals } => {
                let t: Vec<String> = totals.iter().map(|(s, v)| format!("{s} {v}")).collect();
                format!("終わり: {}", t.join(" / "))
            }
            Event::Ignored {
                seat: Some(s),
                reason,
            } => format!("({s} の操作を無視: {})", ignore(*reason)),
            Event::Ignored { seat: None, reason } => format!("(無視: {})", ignore(*reason)),
        }
    }

    fn state(s: &Auction) -> Vec<String> {
        lines(&view(s, None))
    }
}

impl NarrateAs for AuctionText {
    /// 人数の外の席は「pN その席はない」。
    fn state_as(s: &Auction, role: &Role) -> Vec<String> {
        match role {
            Role::Seat(seat) if s.phase != Phase::Ready && seat.0 >= s.players => {
                vec![format!("{seat} その席はない")]
            }
            _ => lines(&view(s, Some(*role))),
        }
    }
}

/// 見え方を文言にする(審判・各役割で共通)。
pub fn lines(v: &View) -> Vec<String> {
    let head = match v.phase {
        Phase::Ready => return vec!["始める前".into()],
        Phase::Bidding => format!(
            "{}人 {}品目 見積もり {}",
            v.players,
            v.round,
            v.estimate.map_or("-".into(), |e| e.to_string())
        ),
        Phase::Finished => format!("{}人 決着", v.players),
    };
    let mut out = vec![head];
    for sv in &v.seats {
        let won: Vec<String> = sv
            .won
            .iter()
            .map(|(e, val)| match val {
                Some(v) => format!("{e}→{v}"),
                None => format!("{e}→?"),
            })
            .collect();
        let won = if won.is_empty() {
            "なし".into()
        } else {
            won.join(" ")
        };
        let bid = match (sv.has_bid, sv.bid) {
            (false, _) => String::new(),
            (true, Some(b)) => format!(" / 入札 {b}"),
            (true, None) => " / 入札 ?".into(),
        };
        let total = sv.total.map_or(String::new(), |t| format!(" / 合計 {t}"));
        out.push(format!(
            "{} 所持金 {} / 品 {won}{bid}{total}",
            sv.seat, sv.coins
        ));
    }
    out
}
