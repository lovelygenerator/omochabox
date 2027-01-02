//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。

use crate::reversi::rules::Rules;
use crate::reversi::{Event, Ignore, Reason, Reversi, Side, Square};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
pub const ENTRIES: &[Entry] = &[Entry::new::<ReversiText>("reversi")];

/// リバーシの表示。
pub struct ReversiText;

fn side(s: Side) -> &'static str {
    match s {
        Side::Black => "黒",
        Side::White => "白",
    }
}

fn list(squares: &[Square]) -> String {
    squares
        .iter()
        .map(Square::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

fn result(winner: Option<Side>, reason: Reason) -> String {
    match (winner, reason) {
        (Some(s), Reason::NoMoves) => format!("{}の勝ち", side(s)),
        (Some(s), Reason::Resign) => format!("{}の投了で、{}の勝ち", side(s.other()), side(s)),
        (None, _) => "引き分け".into(),
    }
}

impl Narrate for ReversiText {
    type Rules = Rules;
    const STEP: &'static str = "手";

    fn event(e: &Event) -> String {
        match e {
            Event::Placed { side: s, at } => format!("{}が {at} に置いた", side(*s)),
            Event::Flipped { side: s, squares } => format!(
                "{} 個が{}になった({})",
                squares.len(),
                side(*s),
                list(squares)
            ),
            Event::Passed { side: s } => format!("{}は置ける升がないのでパス", side(*s)),
            Event::Finished {
                winner,
                reason,
                black,
                white,
            } => format!("{}(黒 {black} / 白 {white})", result(*winner, *reason)),
            Event::SetUp { turn } => format!("盤を仕込んだ({}の番)", side(*turn)),
            Event::Ignored { reason } => format!(
                "(無視: {})",
                match reason {
                    Ignore::Occupied => "もう石がある",
                    Ignore::NothingToFlip => "1個も挟めない",
                    Ignore::GameOver => "もう決着した",
                }
            ),
        }
    }

    /// 盤と、手番の側の置ける升(`*`)。
    fn state(s: &Reversi) -> Vec<String> {
        let moves = s.legal_moves();
        let head = match s.end {
            Some(end) => result(end.winner, end.reason),
            None => format!("{}の番・置ける升 {}", side(s.turn), list(&moves)),
        };
        let mut out = vec![
            format!(
                "{} 手・黒 {} / 白 {}・{head}",
                s.moves,
                s.board.count(Side::Black),
                s.board.count(Side::White)
            ),
            "  a b c d e f g h".into(),
        ];
        let cells: Vec<Square> = crate::reversi::Board::squares().collect();
        for (i, row) in cells.chunks(8).enumerate() {
            let mut line = (i + 1).to_string();
            for &at in row {
                line.push(' ');
                line.push(match s.board.at(at) {
                    Some(side) => side.letter(),
                    None if moves.contains(&at) => '*',
                    None => '.',
                });
            }
            out.push(line);
        }
        out
    }
}
