//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。

use crate::gomoku::rules::Rules;
use crate::gomoku::{Board, Event, Gomoku, Ignore, Point, Reason, Rule, Side, SIZE};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
pub const ENTRIES: &[Entry] = &[Entry::new::<GomokuText>("gomoku")];

/// 五目並べの表示。
pub struct GomokuText;

fn side(s: Side) -> &'static str {
    match s {
        Side::Black => "黒",
        Side::White => "白",
    }
}

fn rule(r: Rule) -> &'static str {
    match r {
        Rule::Free => "禁じ手なし",
        Rule::Renju => "黒に禁じ手あり",
    }
}

fn list(points: &[Point]) -> String {
    points
        .iter()
        .map(Point::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

fn result(winner: Option<Side>, reason: Reason) -> String {
    match (winner, reason) {
        (Some(s), Reason::Resign) => format!("{}の投了で、{}の勝ち", side(s.other()), side(s)),
        (Some(s), _) => format!("{}の勝ち", side(s)),
        (None, _) => "置ける所がなく、引き分け".into(),
    }
}

impl Narrate for GomokuText {
    type Rules = Rules;
    const STEP: &'static str = "手";

    fn event(e: &Event) -> String {
        match e {
            Event::Started { rule: r } => format!("{}で始める", rule(*r)),
            Event::Placed { side: s, at } => format!("{}が {at} に置いた", side(*s)),
            Event::Lined { side: s, points } => {
                format!("{}が並べた({})", side(*s), list(points))
            }
            Event::Finished { winner, reason } => result(*winner, *reason),
            Event::SetUp { rule: r, turn } => {
                format!("盤を仕込んだ({}・{}の番)", rule(*r), side(*turn))
            }
            Event::Ignored { reason } => format!(
                "(無視: {})",
                match reason {
                    Ignore::Occupied => "もう石がある",
                    Ignore::Overline => "禁じ手。長連になる",
                    Ignore::DoubleFour => "禁じ手。四四になる",
                    Ignore::DoubleThree => "禁じ手。三三になる",
                    Ignore::Started => "もう始まっている",
                    Ignore::GameOver => "もう決着した",
                }
            ),
        }
    }

    /// 盤と、手番の側の禁じ手の交点(`x`)。
    fn state(s: &Gomoku) -> Vec<String> {
        let fouls = s.fouls();
        let head = match s.end {
            Some(end) => result(end.winner, end.reason),
            None => format!("{}の番", side(s.turn)),
        };
        let mut out = vec![
            format!("{} 手・{}・{head}", s.moves, rule(s.rule)),
            "   a b c d e f g h i j k l m n o".into(),
        ];
        let points: Vec<Point> = Board::points().collect();
        for (i, row) in points.chunks(SIZE).enumerate() {
            let mut line = format!("{:>2}", SIZE - i);
            for &at in row {
                line.push(' ');
                line.push(match s.board.at(at) {
                    Some(side) => side.letter(),
                    None if fouls.contains(&at) => 'x',
                    None => '.',
                });
            }
            out.push(line);
        }
        out
    }
}
