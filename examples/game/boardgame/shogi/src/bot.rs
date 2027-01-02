//! 対戦相手(SPEC 10 章)。読み方は共通の部品(`omochabox-bot`)で、ここに書くのは局面の点数・手の並べ方と相手の一覧だけ。
//!
//! 相手を増やすときは `ROSTER` に1行足す。強さ(`Skill`)と性格(`Style`)はどちらもデータ。

use omochabox::Rng;
use omochabox_bot::{search, Bot, Look, Npc, Sight, Skill};

use crate::shogi::rules::{Command, Rules};
use crate::shogi::{Man, Move, Piece, Position, Seen, Shogi, Side, Square};

/// 性格: 局面の点数の重み。駒の値(歩 = 100)は共通。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    /// 金銀と成駒が、相手の玉に1升近いごとの点
    pub hunt: i32,
    /// 金銀と成駒が、自分の玉に1升近いごとの点
    pub guard: i32,
    /// 歩が1段進むごとの点
    pub march: i32,
    /// 自分の玉が1段奥にいるごとの点
    pub castle: i32,
}

/// 攻めと守りの両方を見る。
const BALANCED: Style = Style {
    hunt: 4,
    guard: 4,
    march: 3,
    castle: 8,
};
/// 相手の玉に駒を寄せる。
const HUNTING: Style = Style {
    hunt: 16,
    guard: 0,
    ..BALANCED
};
/// 自分の玉を囲う。
const GUARDING: Style = Style {
    hunt: 0,
    guard: 16,
    castle: 20,
    ..BALANCED
};
/// 駒の損得だけを見る。
const COUNTING: Style = Style {
    hunt: 0,
    guard: 0,
    march: 0,
    castle: 0,
};

/// 対戦相手の一覧。強さの順に並べ、性格の違う相手を後に置く。入玉宣言はしない。
pub const ROSTER: &[Npc<Style>] = &[
    Npc::new("novice", Skill::new(1).slip(50).margin(60), BALANCED),
    Npc::new("casual", Skill::new(1).slip(15).margin(30), BALANCED),
    Npc::new("skilled", Skill::new(2).slip(5).margin(15), BALANCED),
    Npc::new("expert", Skill::new(3), BALANCED),
    Npc::new("hunter", Skill::new(2), HUNTING),
    Npc::new("guard", Skill::new(2), GUARDING),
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
    history: &'a [Seen],
    style: &'a Style,
}

impl<'a> Node<'a> {
    /// 決着の後は `None`。
    fn new(state: &'a Shogi, style: &'a Style) -> Option<Self> {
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
        let total = |side: Side| {
            let board: i32 = p
                .men()
                .filter(|(_, m)| m.side == side)
                .map(|(at, m)| value(m) + place(self.style, at, m, kings))
                .sum();
            let hand = p.hands.iter(side);
            board + hand.map(|(q, n)| held(q) * i32::from(n)).sum::<i32>()
        };
        total(p.turn) - total(p.turn.other())
    }

    fn look(&self, depth: u32, ply: u32) -> Look<Move> {
        let p = &self.position;
        // 一度現れた局面に戻る手は、千日手に近づくので 0 と見る
        if ply == 1 && self.history.iter().any(|s| s.position == *p) {
            return Look::Score(0);
        }
        let mated = Look::Score(ply as i32 - search::WIN);
        if depth == 0 {
            // 合法手を作るのは重いので、王手のときだけ詰みを調べる
            return match p.in_check(p.turn) && p.legal_moves().is_empty() {
                true => mated,
                false => Look::Stand(self.score()),
            };
        }
        let moves = self.moves();
        if moves.is_empty() {
            return mated;
        }
        Look::Moves(moves)
    }

    /// 盤の駒の取り合いは、終わるまで読む。
    fn noisy(&self) -> Vec<Move> {
        let p = &self.position;
        let mut takes = p.board_moves();
        takes.retain(|mv| p.at(mv.to()).is_some());
        ordered(p, takes)
    }
}

/// 手で増える駒の値。
fn gain(p: &Position, mv: Move) -> i32 {
    match mv {
        Move::Drop { .. } => 0,
        Move::Go { from, to, promote } => {
            let taken = p.at(to).map_or(0, |m| value(m) + held(m.piece));
            let grown = p.at(from).filter(|_| promote).map_or(0, |m| {
                let promoted = true;
                value(Man { promoted, ..m }) - value(m)
            });
            taken + grown
        }
    }
}

/// 得をする手を先にする(打ち切りが早くなる)。同じ得なら安い駒を先にする。
fn ordered(p: &Position, mut moves: Vec<Move>) -> Vec<Move> {
    moves.sort_by_cached_key(|&mv| {
        let cost = match mv {
            Move::Go { from, .. } => p.at(from).map_or(0, value),
            Move::Drop { .. } => 0,
        };
        match gain(p, mv) {
            0 => 0,
            gain => cost - 100 * gain,
        }
    });
    moves
}

/// 盤の駒の値(歩 = 100)。
fn value(man: Man) -> i32 {
    match (man.piece, man.promoted) {
        (Piece::Pawn, false) => 100,
        (Piece::Lance, false) => 300,
        (Piece::Knight, false) => 350,
        (Piece::Silver, false) => 500,
        (Piece::Bishop, false) => 800,
        (Piece::Rook, false) => 1_000,
        (Piece::Bishop, true) => 1_100,
        (Piece::Rook, true) => 1_300,
        (Piece::Gold, _) | (_, true) => 600,
        (Piece::King, _) => 0,
    }
}

/// 持ち駒の値。どこにでも打てる分、盤にあるときより少し高い。
fn held(piece: Piece) -> i32 {
    let promoted = false;
    let side = Side::Sente;
    value(Man {
        side,
        piece,
        promoted,
    }) * 11
        / 10
}

/// 位置の値。両方の玉に近い金銀と成駒・進んだ歩・奥の段の自分の玉を、性格の重みで見る。
fn place(style: &Style, at: Square, man: Man, kings: [Option<Square>; 2]) -> i32 {
    // 玉までの近さ 0〜8
    let near = |side: Side| {
        kings[side as usize].map_or(0, |k| {
            8 - (k.file() - at.file())
                .abs()
                .max((k.rank() - at.rank()).abs())
        })
    };
    let depth = man.side.depth(at);
    match (man.piece, man.promoted) {
        (Piece::King, _) => style.castle * depth,
        (Piece::Pawn, false) => style.march * (9 - depth),
        (Piece::Gold | Piece::Silver, _) | (_, true) => {
            style.hunt * near(man.side.other()) + style.guard * near(man.side)
        }
        (Piece::Rook | Piece::Bishop | Piece::Knight | Piece::Lance, false) => 0,
    }
}
