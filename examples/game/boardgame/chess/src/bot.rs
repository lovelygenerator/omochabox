//! 対戦相手(SPEC 10 章)。読み方は共通の部品(`omochabox-bot`)で、ここに書くのは局面の点数・手の並べ方と相手の一覧だけ。
//!
//! 相手を増やすときは `ROSTER` に1行足す。強さ(`Skill`)と性格(`Style`)はどちらもデータ。

use omochabox::Rng;
use omochabox_bot::{search, Bot, Look, Npc, Sight, Skill};

use crate::chess::rules::{Command, Rules};
use crate::chess::{Chess, Man, Move, Piece, Position, Side, Square};

/// 性格: 局面の点数の重み。駒の値(ポーン = 100)は共通。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    /// 位置の値(中央に近い駒・元の段の王など)の割合(%)
    pub place: i32,
    /// 駒が相手の王に1升近いごとの点
    pub hunt: i32,
    /// ポーンが1升進むごとの点
    pub march: i32,
}

/// 駒の値と位置の両方を見る。
const BALANCED: Style = Style {
    place: 100,
    hunt: 0,
    march: 0,
};
/// 相手の王に駒を寄せる。
const HUNTING: Style = Style {
    hunt: 12,
    ..BALANCED
};
/// ポーンを進める。
const MARCHING: Style = Style {
    march: 20,
    ..BALANCED
};
/// 駒の損得だけを見る。
const COUNTING: Style = Style {
    place: 0,
    ..BALANCED
};

/// 対戦相手の一覧。強さの順に並べ、性格の違う相手を後に置く。引き分けは請求も提案もしない。
pub const ROSTER: &[Npc<Style>] = &[
    Npc::new("novice", Skill::new(1).slip(50).margin(60), BALANCED),
    Npc::new("casual", Skill::new(1).slip(15).margin(30), BALANCED),
    Npc::new("skilled", Skill::new(2).slip(5).margin(15), BALANCED),
    Npc::new("expert", Skill::new(3), BALANCED),
    Npc::new("hunter", Skill::new(2), HUNTING),
    Npc::new("marcher", Skill::new(2), MARCHING),
    Npc::new("counter", Skill::new(2), COUNTING),
];

impl Bot<Rules> for Npc<Style> {
    fn choose(&mut self, rng: &mut Rng, sight: &Sight<'_, Rules>) -> Option<Command> {
        let node = Node::new(sight.view(), &self.style)?;
        let mv = self.skill.choose(rng, &node)?;
        Some(Command::Move { mv })
    }
}

/// 先読みに使う軽い局面。
struct Node<'a> {
    position: Position,
    /// これまでに現れた局面
    history: &'a [Position],
    style: &'a Style,
}

impl<'a> Node<'a> {
    /// 決着の後は `None`。
    fn new(state: &'a Chess, style: &'a Style) -> Option<Self> {
        state.end.is_none().then(|| Node {
            position: state.position.clone(),
            history: &state.history,
            style,
        })
    }
}

impl omochabox_bot::Position for Node<'_> {
    type Move = Move;

    fn moves(&self) -> Vec<Move> {
        ordered(&self.position, self.position.legal_moves())
    }

    fn play(&self, mv: &Move) -> Self {
        Node {
            position: self.position.apply(*mv).0,
            ..*self
        }
    }

    /// 手番の側から見た、駒の値と位置の差。
    fn score(&self) -> i32 {
        let p = &self.position;
        let kings = Side::BOTH.map(|s| p.king(s));
        p.men()
            .map(|(at, m)| {
                let v = value(m.piece) + taste(self.style, at, m, kings[m.side.other() as usize]);
                if m.side == p.turn {
                    v
                } else {
                    -v
                }
            })
            .sum()
    }

    fn look(&self, depth: u32, ply: u32) -> Look<Move> {
        let p = &self.position;
        // 一度現れた局面に戻る手は、引き分けに近づくので 0 と見る
        if p.is_dead() || (ply == 1 && self.history.contains(p)) {
            return Look::Score(0);
        }
        let moves = p.legal_moves();
        if moves.is_empty() {
            let mated = p.in_check(p.turn);
            return Look::Score(if mated { ply as i32 - search::WIN } else { 0 });
        }
        match depth {
            0 => Look::Stand(self.score()),
            _ => Look::Moves(ordered(p, moves)),
        }
    }

    /// 駒の取り合いは、終わるまで読む。
    fn noisy(&self) -> Vec<Move> {
        let p = &self.position;
        let mut moves = p.legal_moves();
        moves.retain(|mv| p.at(mv.to).is_some());
        ordered(p, moves)
    }
}

/// 性格による、駒の置き場所の点。`target` は相手の王の升。
fn taste(style: &Style, at: Square, man: Man, target: Option<Square>) -> i32 {
    let place = style.place * place(at, man) / 100;
    let extra = match man.piece {
        Piece::King => 0,
        Piece::Pawn => style.march * advance(at, man.side),
        _ => target.map_or(0, |k| {
            let far = (k.file() - at.file())
                .abs()
                .max((k.rank() - at.rank()).abs());
            style.hunt * (7 - far)
        }),
    };
    place + extra
}

/// 自分の側の端の段から進んだ段の数。
fn advance(at: Square, side: Side) -> i32 {
    match side {
        Side::White => at.rank(),
        Side::Black => 7 - at.rank(),
    }
}

/// 取る手と昇格を先にする(打ち切りが早くなる)。
fn ordered(p: &Position, mut moves: Vec<Move>) -> Vec<Move> {
    moves.sort_by_key(|mv| {
        let gain = p.at(mv.to).map_or(0, |m| value(m.piece)) + mv.promotion.map_or(0, value);
        let cost = p.at(mv.from).map_or(0, |m| value(m.piece));
        if gain == 0 {
            0
        } else {
            cost - 100 * gain
        }
    });
    moves
}

/// 駒の値(ポーン = 100)。
fn value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight => 320,
        Piece::Bishop => 330,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 0,
    }
}

/// 位置の値。中央に近い駒・進んだポーン・元の段の王を少し高く見る。
fn place(at: Square, man: Man) -> i32 {
    // 端から中央へ 0〜3
    let center = |n: i32| n.min(7 - n);
    let middle = center(at.file()) + center(at.rank());
    let advance = advance(at, man.side);
    match man.piece {
        Piece::Pawn => 5 * advance + 2 * center(at.file()),
        Piece::Knight | Piece::Bishop => 5 * middle,
        Piece::Rook | Piece::Queen => middle,
        Piece::King => -5 * advance,
    }
}
