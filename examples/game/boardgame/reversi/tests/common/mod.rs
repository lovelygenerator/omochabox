//! テストの共通部品: 不変条件(SPEC 11 章)とランダムな操作。
#![allow(dead_code)]

use game_boardgame_reversi::bot::{Style, ROSTER};
use game_boardgame_reversi::reversi::rules::Command;
use game_boardgame_reversi::reversi::{Board, Event, Reason, Reversi, Side};
use omochabox_bot::Npc;
use omochabox_runtime::testing::{Op, Rng};

/// 11 章のコマンド生成: 合法手 90%・盤全体の升 9.5%・投了 0.5%。
pub fn random(rng: &mut Rng, s: &Reversi) -> Command {
    let all: Vec<_> = Board::squares().collect();
    match rng.below(200) {
        0 => Command::Resign,
        1..=19 => Command::Place {
            at: all[rng.below(64) as usize],
        },
        _ => any(rng, s).unwrap_or(Command::Resign),
    }
}

/// 合法手のどれか。決着の後は `None`。
pub fn any(rng: &mut Rng, s: &Reversi) -> Option<Command> {
    let moves = s.legal_moves();
    (!moves.is_empty()).then(|| Command::Place {
        at: rng.pick(&moves),
    })
}

/// I-01〜I-06。
pub fn invariants(
    op: Op<'_, Command>,
    before: &Reversi,
    after: &Reversi,
    events: &[Event],
) -> Result<(), String> {
    let count = |s: &Reversi, side| i32::from(s.board.count(side));
    if let (Op::Command(Command::Place { at }), [Event::Placed { side, at: placed }, ..]) =
        (op, events)
    {
        let Some(Event::Flipped { squares, .. }) = events.get(1) else {
            return Err("I-02: 置いたのに返していない".into());
        };
        let (n, other) = (squares.len() as i32, side.other());
        if at != placed
            || count(after, *side) != count(before, *side) + 1 + n
            || count(after, other) != count(before, other) - n
        {
            return Err(format!("I-01: 石の数の増減が合わない({side} が {n} 個)"));
        }
        if n == 0 || squares.iter().any(|&q| before.board.at(q) != Some(other)) {
            return Err(format!("I-02: 相手の石でない升を返した: {squares:?}"));
        }
    }
    let can = [Side::Black, Side::White].map(|s| after.board.can_move(s));
    match after.end {
        None if after.legal_moves().is_empty() => {
            return Err("I-03: 手番の側が置けない".into());
        }
        Some(end) if end.reason == Reason::NoMoves => {
            let (b, w) = (count(after, Side::Black), count(after, Side::White));
            let winner = match b - w {
                0 => None,
                d if d > 0 => Some(Side::Black),
                _ => Some(Side::White),
            };
            if can != [false, false] || end.winner != winner {
                return Err(format!("I-04: 終局が合わない: {end:?}"));
            }
        }
        _ => {}
    }
    if matches!(events, [Event::Ignored { .. }]) && before != after {
        return Err("I-05: 無視したのに状態が変わった".into());
    }
    let discs = count(after, Side::Black) + count(after, Side::White);
    if discs != i32::from(after.moves) + 4 {
        return Err(format!("I-06: 石 {discs} 個・{} 手", after.moves));
    }
    Ok(())
}

/// 一覧の対戦相手を名前で引く。
pub fn npc(name: &str) -> Npc<Style> {
    *ROSTER
        .iter()
        .find(|n| n.name == name)
        .unwrap_or_else(|| panic!("{name} は一覧にない"))
}
