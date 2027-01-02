//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。

use crate::shogi::rules::Rules;
use crate::shogi::{name, place, End, Event, Ignore, Man, Piece, Position, Reason, Shogi, Side};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
pub const ENTRIES: &[Entry] = &[Entry::new::<ShogiText>("shogi")];

/// 将棋の表示。
pub struct ShogiText;

fn side(s: Side) -> &'static str {
    match s {
        Side::Sente => "先手",
        Side::Gote => "後手",
    }
}

fn reason(r: Reason) -> &'static str {
    match r {
        Reason::Checkmate => "詰み",
        Reason::NoMoves => "指せる手がない",
        Reason::Resign => "投了",
        Reason::Repetition => "千日手",
        Reason::PerpetualCheck => "連続王手の千日手",
        Reason::Declaration => "入玉宣言",
        Reason::Impasse => "持将棋。入玉宣言",
        Reason::MoveLimit => "持将棋。500 手",
    }
}

fn ignore(r: Ignore) -> &'static str {
    match r {
        Ignore::NoPiece => "その升に駒がない",
        Ignore::NotYourPiece => "相手の駒",
        Ignore::Unreachable => "その駒はそこへ動けない",
        Ignore::CannotPromote => "その手では成れない",
        Ignore::DeadEnd => "行き所のない駒になる",
        Ignore::NotInHand => "持ち駒にない",
        Ignore::Occupied => "打つ升に駒がある",
        Ignore::TwoPawns => "二歩",
        Ignore::PawnDropMate => "打ち歩詰め",
        Ignore::KingInCheck => "自分の玉に王手がかかっている",
        Ignore::KingOutside => "玉が敵陣に入っていない",
        Ignore::TooFewMen => "敵陣の駒が 10 枚ない",
        Ignore::TooFewPoints => "点が 24 点ない",
        Ignore::GameOver => "もう決着した",
    }
}

fn result(end: End) -> String {
    match end.winner {
        Some(s) => format!("{}の勝ち({})", side(s), reason(end.reason)),
        None => format!("引き分け({})", reason(end.reason)),
    }
}

/// 盤の図の1升(2桁)。後手の駒は `v` を付ける。成った銀・桂・香は1字の略字で書く。
fn cell(man: Option<Man>) -> String {
    let Some(m) = man else {
        return " ・".into();
    };
    let text = match (m.piece, m.promoted) {
        (Piece::Silver, true) => "全",
        (Piece::Knight, true) => "圭",
        (Piece::Lance, true) => "杏",
        (piece, promoted) => name(piece, promoted),
    };
    let head = match m.side {
        Side::Sente => ' ',
        Side::Gote => 'v',
    };
    format!("{head}{text}")
}

fn hand(s: &Shogi, of: Side) -> String {
    let list: Vec<String> = s
        .position
        .hands
        .iter(of)
        .map(|(p, n)| match n {
            1 => name(p, false).to_string(),
            n => format!("{}{n}", name(p, false)),
        })
        .collect();
    let text = if list.is_empty() {
        "なし".into()
    } else {
        list.join(" ")
    };
    format!("{}の持ち駒: {text}", side(of))
}

impl Narrate for ShogiText {
    type Rules = Rules;
    const STEP: &'static str = "手";

    fn event(e: &Event) -> String {
        match e {
            Event::Moved { number, kifu, .. } | Event::Dropped { number, kifu, .. } => {
                format!("{number} {kifu}")
            }
            Event::Captured { man, at } => format!(
                "{} の{}の{}を取り、持ち駒に{}を加えた",
                place(*at),
                side(man.side),
                name(man.piece, man.promoted),
                name(man.piece, false)
            ),
            Event::Promoted { man, at } => format!(
                "{} で{}が{}に成った",
                place(*at),
                name(man.piece, false),
                name(man.piece, true)
            ),
            Event::Checked { side: s } => format!("{}の玉に王手", side(*s)),
            Event::Finished { winner, reason } => result(End {
                winner: *winner,
                reason: *reason,
            }),
            Event::SetUp { sfen } => format!("局面を仕込んだ({}の番)", side(sfen.position.turn)),
            Event::Ignored { reason } => format!("(無視: {})", ignore(*reason)),
        }
    }

    /// 盤(後手の駒は `v`)・持ち駒・SFEN。
    fn state(s: &Shogi) -> Vec<String> {
        let head = match s.end {
            Some(end) => result(end),
            None => format!(
                "{} 手目・{}の番・合法手 {}",
                s.number,
                side(s.position.turn),
                s.legal_moves().len()
            ),
        };
        let mut out = vec![
            head,
            hand(s, Side::Gote),
            "  9  8  7  6  5  4  3  2  1".into(),
        ];
        let men: Vec<Option<Man>> = Position::squares().map(|q| s.position.at(q)).collect();
        for (row, rank) in men.chunks(9).zip("一二三四五六七八九".chars()) {
            let cells: String = row.iter().map(|m| cell(*m)).collect();
            out.push(format!("{cells} {rank}"));
        }
        out.push(hand(s, Side::Sente));
        out.push(format!("SFEN {}", s.sfen()));
        out
    }
}
