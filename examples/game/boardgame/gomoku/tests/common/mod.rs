//! テストの共通部品: 不変条件(SPEC 11 章)とランダムな操作。
#![allow(dead_code)]

use game_boardgame_gomoku::bot::{Style, ROSTER};
use game_boardgame_gomoku::gomoku::rules::Command;
use game_boardgame_gomoku::gomoku::{Board, Event, Gomoku, Point, Reason, Rule, Side};
use omochabox::Arg;
use omochabox_bot::{ask, Npc};
use omochabox_kit::Coord;
use omochabox_runtime::testing::{Op, Rng};

/// 11 章のコマンド生成。
pub fn random(rng: &mut Rng, s: &Gomoku) -> Command {
    let any = |rng: &mut Rng, points: &[Point]| points[rng.below(points.len() as u64) as usize];
    if s.moves == 0 && rng.below(2) == 0 {
        let rule = Rule::ALL[rng.below(2) as usize];
        return Command::Start { rule };
    }
    match rng.below(200) {
        0 => Command::Resign,
        1 => Command::Start { rule: Rule::Free },
        2..=19 => Command::Place {
            at: any(rng, &Board::points().collect::<Vec<_>>()),
        },
        20..=39 if !s.fouls().is_empty() => Command::Place {
            at: any(rng, &s.fouls()),
        },
        40..=44 => {
            // 並びを伸ばす手も混ぜる(決着まで進む局が増える)
            let mut bot = npc("builder");
            ask(
                &mut bot,
                &mut omochabox::Rng::new(rng.below(1000)),
                s,
                &s.turn,
            )
            .unwrap_or(Command::Resign)
        }
        45..=189 => {
            let near = near(s);
            Command::Place {
                at: any(rng, &near),
            }
        }
        _ => any_legal(rng, s).unwrap_or(Command::Resign),
    }
}

/// 石のある交点から2つ以内で、置いても勝ちにならない交点。石が固まり、禁じ手の形ができやすい。
/// なければ置ける交点の全部(決着の後は盤全体)。
fn near(s: &Gomoku) -> Vec<Point> {
    let stones: Vec<_> = Board::points()
        .filter(|&p| s.board.at(p).is_some())
        .map(Coord::xy)
        .collect();
    let mut points = s.legal_moves();
    if points.is_empty() {
        return Board::points().collect();
    }
    let all = points.clone();
    points.retain(|p| {
        let (x, y) = p.xy();
        stones
            .iter()
            .any(|&(a, b)| (a - x).abs().max((b - y).abs()) <= 2)
            && !s.board.wins(s.rule, s.turn, *p)
    });
    if points.is_empty() {
        all
    } else {
        points
    }
}

/// 合法手のどれか。決着の後は `None`。
pub fn any_legal(rng: &mut Rng, s: &Gomoku) -> Option<Command> {
    let moves = s.legal_moves();
    (!moves.is_empty()).then(|| Command::Place {
        at: rng.pick(&moves),
    })
}

/// 一覧の対戦相手を名前で引く。
pub fn npc(name: &str) -> Npc<Style> {
    *ROSTER
        .iter()
        .find(|n| n.name == name)
        .unwrap_or_else(|| panic!("{name} は一覧にない"))
}

/// I-01〜I-06。
pub fn invariants(
    op: Op<'_, Command>,
    before: &Gomoku,
    after: &Gomoku,
    events: &[Event],
) -> Result<(), String> {
    if let (Op::Command(Command::Place { at }), [Event::Placed { side, at: placed }, ..]) =
        (op, events)
    {
        if at != placed
            || before.board.at(*at).is_some()
            || after.board != before.board.placed(*side, *at)
            || after.moves != before.moves + 1
        {
            return Err(format!("I-01: 置いた1個のほかが変わった({side} {at})"));
        }
        if before.rule == Rule::Renju && *side == Side::Black && before.board.foul(*at).is_some() {
            return Err(format!("I-02: 黒が禁じ手の {at} に置けた"));
        }
    }
    let (black, white) = (
        after.board.count(Side::Black),
        after.board.count(Side::White),
    );
    if black + white != after.moves || black < white || black > white + 1 {
        return Err(format!("I-03: 黒 {black}・白 {white}・{} 手", after.moves));
    }
    let lined = events.iter().find_map(|e| match e {
        Event::Lined { side, points } => Some((*side, points)),
        _ => None,
    });
    match after.end {
        None if after.legal_moves().is_empty() => {
            return Err("I-05: 置ける交点がないのに続いている".into());
        }
        Some(end) if end.reason == Reason::Five && before.end.is_none() => {
            let Some((side, points)) = lined else {
                return Err("I-04: 並びのない勝ち".into());
            };
            let own = points.iter().all(|&p| after.board.at(p) == Some(side));
            if end.winner != Some(side) || points.len() < 5 || !own {
                return Err(format!("I-04: 並びが合わない: {points:?}"));
            }
        }
        _ if lined.is_some() => return Err("I-04: 並んだのに決着していない".into()),
        _ => {}
    }
    if matches!(events, [Event::Ignored { .. }]) && before != after {
        return Err("I-06: 無視したのに状態が変わった".into());
    }
    Ok(())
}
