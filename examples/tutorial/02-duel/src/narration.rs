//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。
//! 伏せた形(`card: None`・`seed: None`)の文言も出す。`show` は `NarrateAs::state_as` で役割ごとに出す。

use crate::duel::rules::Rules;
use crate::duel::{view, Duel, Event, Hand, Ignore, Phase, Played, Role, Seat, View};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::{Narrate, NarrateAs};

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
/// 席・観戦者の視点は `--as p1` / `--as p2` / `--as spectator`(付けなければ審判)。
pub const ENTRIES: &[Entry] = &[Entry::with_roles::<DuelText>("duel")];

/// 伏せて出す数字の勝負の表示。`Narrate` は審判の `show`、`NarrateAs` は役割から見た `show`。
pub struct DuelText;

fn ignore(r: Ignore) -> &'static str {
    match r {
        Ignore::NotStarted => "まだ始めていない",
        Ignore::AlreadyStarted => "もう始めている",
        Ignore::Finished => "もう終わった",
        Ignore::AlreadyPlayed => "この回はもう出した",
        Ignore::NotInHand => "その札は持っていない",
    }
}

fn hand(h: Hand) -> String {
    if h.is_empty() {
        return "なし".into();
    }
    h.cards()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

impl Narrate for DuelText {
    type Rules = Rules;
    const STEP: &'static str = "回";

    fn event(e: &Event) -> String {
        match e {
            Event::Started { seed: Some(seed) } => format!("開始: シード {seed}"),
            Event::Started { seed: None } => "開始".into(),
            Event::PrizeShown {
                round,
                prize,
                carry: 0,
            } => format!("{round}回目の賞品: {prize}"),
            Event::PrizeShown {
                round,
                prize,
                carry,
            } => format!("{round}回目の賞品: {prize}(持ち越し {carry})"),
            Event::Played {
                seat,
                card: Some(c),
            } => format!("{seat} が {c} を伏せて出した"),
            Event::Played { seat, card: None } => format!("{seat} が札を伏せて出した"),
            Event::Revealed { p1, p2 } => format!("開く: p1 {p1} / p2 {p2}"),
            Event::Won { seat, points } => format!("{seat} が {points} 点を取った"),
            Event::Tied { carry } => format!("同じ数。賞品を持ち越す(持ち越し {carry})"),
            Event::Finished { p1, p2 } => format!("終わり: p1 {p1} 点 / p2 {p2} 点"),
            Event::Ignored {
                seat: Some(s),
                reason,
            } => format!("({s} の操作を無視: {})", ignore(*reason)),
            Event::Ignored { seat: None, reason } => format!("(無視: {})", ignore(*reason)),
        }
    }

    fn state(s: &Duel) -> Vec<String> {
        lines(&view(s, None))
    }
}

impl NarrateAs for DuelText {
    fn state_as(s: &Duel, role: &Role) -> Vec<String> {
        lines(&view(s, Some(*role)))
    }
}

/// 見え方を文言にする(審判・各役割で共通)。
pub fn lines(v: &View) -> Vec<String> {
    let head = match v.phase {
        Phase::Ready => return vec!["始める前".into()],
        Phase::Bidding => {
            let prize = v.prize.map_or("-".into(), |c| c.to_string());
            if v.carry > 0 {
                format!("{}回目 賞品 {prize}(持ち越し {})", v.round, v.carry)
            } else {
                format!("{}回目 賞品 {prize}", v.round)
            }
        }
        Phase::Finished => match v.carry {
            0 => "決着".into(),
            c => format!("決着(残った持ち越し {c})"),
        },
    };
    let mut out = vec![format!("{head} / 残りの賞品 {}", hand(v.prizes))];
    for seat in Seat::BOTH {
        let sv = &v.seats[seat.index()];
        let played = match sv.played {
            Played::No => String::new(),
            Played::Hidden => " / 出した: ?".into(),
            Played::Shown(c) => format!(" / 出した: {c}"),
        };
        out.push(format!(
            "{seat} {} 点 / 開いていない札 {}{played}",
            sv.score,
            hand(sv.unrevealed)
        ));
    }
    out
}
