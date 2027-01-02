//! テストの共通部品: 不変条件(SPEC 11 章)・ランダムな操作・棋譜の読み取り。
#![allow(dead_code)]

use game_boardgame_chess::bot::{Style, ROSTER};
use game_boardgame_chess::chess::rules::Command;
use game_boardgame_chess::chess::{
    san, Chess, Event, Fen, Move, Piece, Position, Side, Wing, AUTO_QUIET,
};
use omochabox_bot::Npc;
use omochabox_runtime::testing::{Op, Rng};

/// 11 章のコマンド生成: 合法手 95%・でたらめな手 3%・そのほか 2%。
pub fn random(rng: &mut Rng, s: &Chess) -> Command {
    match rng.below(1000) {
        0 => Command::Resign,
        1..=9 => Command::OfferDraw,
        10..=11 => Command::AcceptDraw,
        12..=19 => Command::ClaimDraw,
        20..=49 => {
            let all: Vec<_> = Position::squares().collect();
            let promotion = match rng.below(8) {
                0 => Some(Piece::Queen),
                _ => None,
            };
            Command::Move {
                mv: Move {
                    from: all[rng.below(64) as usize],
                    to: all[rng.below(64) as usize],
                    promotion,
                },
            }
        }
        _ => any(rng, s).unwrap_or(Command::Resign),
    }
}

/// 合法手のどれか。決着の後は `None`。
pub fn any(rng: &mut Rng, s: &Chess) -> Option<Command> {
    let moves = s.legal_moves();
    (!moves.is_empty()).then(|| Command::Move {
        mv: rng.pick(&moves),
    })
}

/// I-01〜I-08。
pub fn invariants(
    op: Op<'_, Command>,
    before: &Chess,
    after: &Chess,
    events: &[Event],
) -> Result<(), String> {
    let p = &after.position;
    let count = |s: &Chess, f: &dyn Fn(Side, Piece) -> bool| {
        s.position.men().filter(|(_, m)| f(m.side, m.piece)).count()
    };
    for side in Side::BOTH {
        if count(after, &|s, q| s == side && q == Piece::King) != 1 {
            return Err(format!("I-01: {side} の王が1つでない"));
        }
        if count(after, &|s, q| s == side && q == Piece::Pawn) > 8 {
            return Err(format!("I-03: {side} のポーンが多い"));
        }
        for wing in Wing::BOTH {
            let man = |file| {
                let at = game_boardgame_chess::chess::Square::new(file, side.home_rank());
                at.and_then(|q| p.at(q))
                    .filter(|m| m.side == side)
                    .map(|m| m.piece)
            };
            let home = man(4) == Some(Piece::King) && man(wing.files().0) == Some(Piece::Rook);
            if p.castling.has(side, wing) && !home {
                return Err(format!("I-05: {side} の {wing} 側の権利が残っている"));
            }
        }
    }
    if p.in_check(p.turn.other()) {
        return Err("I-02: 指した側の王が取られる".into());
    }
    if p.men()
        .any(|(q, m)| m.piece == Piece::Pawn && [0, 7].contains(&q.rank()))
    {
        return Err("I-03: ポーンが端の段にいる".into());
    }
    let taken = events
        .iter()
        .filter(|e| matches!(e, Event::Captured { .. }))
        .count();
    let all = |_: Side, _: Piece| true;
    if count(before, &all) != count(after, &all) + taken {
        return Err(format!("I-04: 駒の数が合わない(取った {taken})"));
    }
    if after.end.is_none()
        && (after.legal_moves().is_empty() || after.quiet >= AUTO_QUIET || after.repeats() >= 5)
    {
        return Err("I-06: 終わるはずの局面が続いている".into());
    }
    if after.history.last() != Some(p) || after.history.len() > usize::from(after.quiet) + 1 {
        return Err("I-07: 履歴が今の局面と合わない".into());
    }
    let fen = after.fen();
    if fen.to_string().parse::<Fen>() != Ok(fen.clone()) {
        return Err(format!("I-08: FEN が往復しない: {fen}"));
    }
    if matches!(op, Op::Command(_)) && matches!(events, [Event::Ignored { .. }]) && before != after
    {
        return Err("I-09: 無視したのに状態が変わった".into());
    }
    Ok(())
}

/// 棋譜(SAN。手数の番号つき)を、合法手の表記と比べて手の列にする。
pub fn read_game(text: &str) -> Vec<Move> {
    let mut p = Chess::default().position;
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let word = word.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        let found: Vec<Move> = p
            .legal_moves()
            .into_iter()
            .filter(|&mv| san(&p, mv) == word)
            .collect();
        let [mv] = found[..] else {
            panic!("{word}: 合う手が {} 個: {p:?}", found.len());
        };
        p = p.apply(mv).0;
        out.push(mv);
    }
    out
}

/// 1858 年、パリのオペラ座での1局(モーフィー 対 ブラウンシュヴァイク公とイズアール伯)。
pub const OPERA: &str = "1.e4 e5 2.Nf3 d6 3.d4 Bg4 4.dxe5 Bxf3 5.Qxf3 dxe5 6.Bc4 Nf6 \
    7.Qb3 Qe7 8.Nc3 c6 9.Bg5 b5 10.Nxb5 cxb5 11.Bxb5+ Nbd7 12.O-O-O Rd8 13.Rxd7 Rxd7 \
    14.Rd1 Qe6 15.Bxd7+ Nxd7 16.Qb8+ Nxb8 17.Rd8#";

/// 1851 年、ロンドンでの1局(アンデルセン 対 キーゼリツキー。「不滅の局」)。
pub const IMMORTAL: &str = "1.e4 e5 2.f4 exf4 3.Bc4 Qh4+ 4.Kf1 b5 5.Bxb5 Nf6 6.Nf3 Qh6 \
    7.d3 Nh5 8.Nh4 Qg5 9.Nf5 c6 10.g4 Nf6 11.Rg1 cxb5 12.h4 Qg6 13.h5 Qg5 14.Qf3 Ng8 \
    15.Bxf4 Qf6 16.Nc3 Bc5 17.Nd5 Qxb2 18.Bd6 Bxg1 19.e5 Qxa1+ 20.Ke2 Na6 21.Nxg7+ Kd8 \
    22.Qf6+ Nxf6 23.Be7#";

/// 一覧の対戦相手を名前で引く。
pub fn npc(name: &str) -> Npc<Style> {
    *ROSTER
        .iter()
        .find(|n| n.name == name)
        .unwrap_or_else(|| panic!("{name} は一覧にない"))
}
