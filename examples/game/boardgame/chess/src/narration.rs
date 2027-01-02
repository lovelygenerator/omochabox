//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。

use crate::chess::rules::Rules;
use crate::chess::{Chess, End, Event, Ignore, Man, Piece, Position, Reason, Side, Wing};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
pub const ENTRIES: &[Entry] = &[Entry::new::<ChessText>("chess")];

/// チェスの表示。
pub struct ChessText;

fn side(s: Side) -> &'static str {
    match s {
        Side::White => "白",
        Side::Black => "黒",
    }
}

fn piece(p: Piece) -> &'static str {
    match p {
        Piece::Pawn => "ポーン",
        Piece::Knight => "ナイト",
        Piece::Bishop => "ビショップ",
        Piece::Rook => "ルーク",
        Piece::Queen => "クイーン",
        Piece::King => "キング",
    }
}

fn reason(r: Reason) -> &'static str {
    match r {
        Reason::Checkmate => "チェックメイト",
        Reason::Resign => "投了",
        Reason::Stalemate => "ステイルメイト",
        Reason::DeadPosition => "駒が足りず、どちらも詰ませられない",
        Reason::Threefold => "同じ局面が3回(請求)",
        Reason::Fivefold => "同じ局面が5回",
        Reason::FiftyMoves => "ポーンの動きも取りもない手が 50 手ずつ(請求)",
        Reason::SeventyFiveMoves => "ポーンの動きも取りもない手が 75 手ずつ",
        Reason::Agreement => "合意",
    }
}

fn ignore(r: Ignore) -> &'static str {
    match r {
        Ignore::NoPiece => "その升に駒がない",
        Ignore::NotYourPiece => "相手の駒",
        Ignore::Unreachable => "その駒はそこへ動けない",
        Ignore::CastlingLost => "キャスリングの権利がない",
        Ignore::CastlingBlocked => "キャスリングの間に駒がある",
        Ignore::CastlingAttacked => "キャスリングで王のいる升か通る升に利きがある",
        Ignore::PromotionNeeded => "昇格する種類を書いていない",
        Ignore::PromotionNotAllowed => "昇格する手ではない",
        Ignore::KingInCheck => "自分のキングが取られる",
        Ignore::OfferPending => "引き分けの提案がもう出ている",
        Ignore::NoOffer => "相手の提案がない",
        Ignore::NothingToClaim => "引き分けを請求できる条件を満たしていない",
        Ignore::GameOver => "もう決着した",
    }
}

fn result(end: End) -> String {
    match end.winner {
        Some(s) => format!("{}の勝ち({})", side(s), reason(end.reason)),
        None => format!("引き分け({})", reason(end.reason)),
    }
}

impl Narrate for ChessText {
    type Rules = Rules;
    const STEP: &'static str = "手";

    fn event(e: &Event) -> String {
        match e {
            Event::Moved {
                number,
                side: s,
                piece: p,
                mv,
                san,
            } => format!(
                "{number}{} {san}  {}の{} {}→{}",
                match s {
                    Side::White => ".",
                    Side::Black => "...",
                },
                side(*s),
                piece(*p),
                mv.from,
                mv.to
            ),
            Event::Captured {
                side: s,
                piece: p,
                at,
                en_passant,
            } => format!(
                "{at} の{}の{}を取った{}",
                side(*s),
                piece(*p),
                if *en_passant {
                    "(アンパッサン)"
                } else {
                    ""
                }
            ),
            Event::Castled { side: s, wing } => format!(
                "{}が{}にキャスリングした",
                side(*s),
                match wing {
                    Wing::King => "キング側",
                    Wing::Queen => "クイーン側",
                }
            ),
            Event::Promoted {
                side: s,
                piece: p,
                at,
            } => {
                format!("{at} の{}のポーンが{}に昇格した", side(*s), piece(*p))
            }
            Event::Checked { side: s } => format!("{}のキングにチェック", side(*s)),
            Event::DrawOffered { side: s } => format!("{}が引き分けを提案した", side(*s)),
            Event::DrawDeclined { side: s } => format!("{}は提案に応じず、指した", side(*s)),
            Event::Finished { winner, reason } => result(End {
                winner: *winner,
                reason: *reason,
            }),
            Event::SetUp { fen } => format!("局面を仕込んだ({}の番)", side(fen.position.turn)),
            Event::Ignored { reason } => format!("(無視: {})", ignore(*reason)),
        }
    }

    /// 盤(白は大文字、黒は小文字)と FEN。
    fn state(s: &Chess) -> Vec<String> {
        let head = match s.end {
            Some(end) => result(end),
            None => {
                let mut head = format!(
                    "{} 手目・{}の番・合法手 {}",
                    s.number,
                    side(s.position.turn),
                    s.legal_moves().len()
                );
                if let Some(from) = s.offer {
                    head += &format!("・{}が引き分けを提案中", side(from));
                }
                head
            }
        };
        let mut out = vec![head, "  a b c d e f g h".into()];
        let men: Vec<Option<Man>> = Position::squares().map(|q| s.position.at(q)).collect();
        for (i, row) in men.chunks(8).enumerate() {
            let mut line = (8 - i).to_string();
            for m in row {
                line.push(' ');
                line.push(m.map_or('.', Man::letter));
            }
            out.push(line);
        }
        out.push(format!("FEN {}", s.fen()));
        out
    }
}
