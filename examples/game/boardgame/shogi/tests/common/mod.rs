//! テストの共通部品: 不変条件(SPEC 11 章)・ランダムな操作・棋譜の読み取り。
#![allow(dead_code)]

use game_boardgame_shogi::bot::{Style, ROSTER};
use game_boardgame_shogi::shogi::rules::Command;
use game_boardgame_shogi::shogi::{
    kifu, Event, Man, Move, Piece, Position, Sfen, Shogi, Side, Square, REPEATS,
};
use omochabox::Arg;
use omochabox_bot::Npc;
use omochabox_runtime::testing::{Op, Rng};

/// 11 章のコマンド生成: 合法手 95%・でたらめな手 4%・宣言と投了が 1%。
pub fn random(rng: &mut Rng, s: &Shogi) -> Command {
    match rng.below(1000) {
        0 => Command::Resign,
        1..=9 => Command::Declare,
        10..=49 => {
            let all: Vec<_> = Position::squares().collect();
            let mut square = || all[rng.below(81) as usize];
            let (from, to) = (square(), square());
            let mv = match rng.below(4) {
                0 => Move::Go {
                    from,
                    to,
                    promote: true,
                },
                1 => Move::Go {
                    from,
                    to,
                    promote: false,
                },
                _ => Move::Drop {
                    piece: Piece::HAND[rng.below(7) as usize],
                    to,
                },
            };
            Command::Move { mv }
        }
        _ => any_legal(rng, s).unwrap_or(Command::Resign),
    }
}

/// 合法手のどれか。決着の後は `None`。
pub fn any_legal(rng: &mut Rng, s: &Shogi) -> Option<Command> {
    let moves = s.legal_moves();
    (!moves.is_empty()).then(|| Command::Move {
        mv: rng.pick(&moves),
    })
}

/// 一覧の対戦相手を名前で引く。
pub fn npc(name: &str) -> Npc<Style> {
    *ROSTER
        .iter()
        .find(|n| n.name == name)
        .unwrap_or_else(|| panic!("{name} は一覧にない"))
}

/// 盤と持ち駒を合わせた枚数。
pub fn count(p: &Position, piece: Piece) -> u8 {
    let board = p.men().filter(|(_, m)| m.piece == piece).count() as u8;
    board
        + Side::BOTH
            .map(|s| p.hands.count(s, piece))
            .iter()
            .sum::<u8>()
}

/// I-01〜I-07。
pub fn invariants(
    op: Op<'_, Command>,
    before: &Shogi,
    after: &Shogi,
    events: &[Event],
) -> Result<(), String> {
    let p = &after.position;
    for piece in Piece::ALL {
        if count(&before.position, *piece) != count(p, *piece) {
            return Err(format!("I-01: {piece} の枚数が変わった"));
        }
    }
    for side in Side::BOTH {
        let mine: Vec<(Square, Man)> = p.men().filter(|(_, m)| m.side == side).collect();
        if mine.iter().filter(|(_, m)| m.piece == Piece::King).count() != 1 {
            return Err(format!("I-02: {side} の玉が1枚でない"));
        }
        let plain = || mine.iter().filter(|(_, m)| !m.promoted);
        if plain().any(|(q, m)| side.depth(*q) <= m.piece.dead_ranks()) {
            return Err(format!("I-04: {side} に行き所のない駒がある"));
        }
        let pawns = |file| plain().filter(move |(q, m)| m.piece == Piece::Pawn && q.file() == file);
        if (1..=9).any(|file| pawns(file).count() > 1) {
            return Err(format!("I-04: {side} が二歩"));
        }
    }
    if p.in_check(p.turn.other()) {
        return Err("I-03: 指した側の玉が取られる".into());
    }
    if after.end.is_none() && (after.legal_moves().is_empty() || after.repeats() >= REPEATS) {
        return Err("I-05: 終わるはずの局面が続いている".into());
    }
    if after.history.last().map(|s| &s.position) != Some(p)
        || after.history.len() != usize::from(after.number)
    {
        return Err("I-06: 履歴が今の局面・手数と合わない".into());
    }
    let sfen = after.sfen();
    if after.number <= 500 && sfen.to_string().parse::<Sfen>() != Ok(sfen.clone()) {
        return Err(format!("I-07: SFEN が往復しない: {sfen}"));
    }
    if matches!(op, Op::Command(_)) && matches!(events, [Event::Ignored { .. }]) && before != after
    {
        return Err("I-08: 無視したのに状態が変わった".into());
    }
    Ok(())
}

/// 棋譜(空白区切り)を、合法手の表記と比べて手の列にする。
pub fn read_game(text: &str) -> Vec<Move> {
    let mut p = Shogi::default().position;
    let mut last = None;
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let found: Vec<Move> = p
            .legal_moves()
            .into_iter()
            .filter(|&mv| kifu(&p, mv, last) == word)
            .collect();
        let [mv] = found[..] else {
            panic!(
                "{} 手目 {word}: 合う手が {} 個: {p:?}",
                out.len() + 1,
                found.len()
            );
        };
        p = p.apply(mv).0;
        last = Some(mv.to());
        out.push(mv);
    }
    out
}

/// 1607 年の1局(初代大橋宗桂 対 本因坊算砂)。現存する最も古い棋譜とされる。133 手で先手の勝ち。
pub const OLDEST: &str = "
▲７六歩 △３四歩 ▲４八銀 △４四歩 ▲４六歩 △４二銀 ▲４七銀 △４三銀 ▲３六歩 △４二飛
▲４八飛 △３三角 ▲１六歩 △１四歩 ▲２六歩 △６二玉 ▲６八玉 △７二玉 ▲７八玉 △６二銀
▲５八金右 △５四歩 ▲５六歩 △５三銀 ▲６八銀 △６四歩 ▲６六歩 △５二金左 ▲６七銀 △６三金
▲９六歩 △９四歩 ▲８六歩 △７四歩 ▲８七玉 △８二玉 ▲７八金 △７二金 ▲７七桂 △８四歩
▲３八飛 △３二飛 ▲２五歩 △５一角 ▲２八飛 △２二飛 ▲６五歩 △７三桂 ▲６四歩 △同金
▲４五歩 △３三角 ▲３七桂 △６五歩 ▲２九飛 △７五歩 ▲同歩 △同金 ▲７六歩 △７四金
▲６九飛 △６四銀 ▲６五桂 △同桂 ▲６六歩 △８五歩 ▲同歩 △７七歩 ▲７九金 △７五桂
▲同歩 △同銀 ▲７六歩 △８六歩 ▲９八玉 △９五歩 ▲７五歩 △同金 ▲７六銀打 △同金
▲同銀 △９六歩 ▲６五歩 △７八銀 ▲９二歩 △同香 ▲８四桂 △５一角 ▲７四桂 △８三玉
▲９二桂成 △同玉 ▲７七角 △６九銀成 ▲同金 △７五歩 ▲９三歩 △８一玉 ▲８六角 △７六歩
▲９二金 △７一玉 ▲５三角成 △６一玉 ▲６四香 △６二歩 ▲４三馬 △５二桂 ▲８七玉 △８九飛
▲７八玉 △７七歩成 ▲同玉 △６九飛成 ▲５三銀 △６六銀 ▲８六玉 △８九龍 ▲９五玉 △６三歩
▲６二銀打 △同角 ▲同銀成 △同金 ▲同桂成 △同玉 ▲５三角 △７三玉 ▲８四金 △７二玉
▲７三歩 △６一玉 ▲６三香成";
