//! 対戦相手(SPEC 10 章)。読み方は共通の部品(`omochabox-bot`)で、ここに書くのは局面の点数と相手の一覧だけ。
//!
//! 相手を増やすときは `ROSTER` に1行足す。強さ(`Skill`)と性格(`Style`)はどちらもデータ。

use omochabox::Rng;
use omochabox_bot::{Bot, Look, Npc, Position, Sight, Skill};
use omochabox_kit::Coord;

use crate::reversi::rules::{Command, Rules};
use crate::reversi::{Board, Reversi, Side, Square};

/// 性格: 局面の点数の重み。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    /// 隅(隅を渡しやすい隣の升は、この割合で低くなる)
    pub corner: i32,
    /// 置ける升の数の差
    pub mobility: i32,
    /// 石の数の差
    pub discs: i32,
}

/// 隅と置ける升の両方を見る。
const BALANCED: Style = Style {
    corner: 100,
    mobility: 4,
    discs: 0,
};
/// 今の石の数だけを見る。
const GREEDY: Style = Style {
    corner: 0,
    mobility: 0,
    discs: 10,
};
/// 隅だけを見る。
const CORNERS: Style = Style {
    mobility: 0,
    ..BALANCED
};
/// 相手の置ける升を減らす。
const BINDING: Style = Style {
    corner: 20,
    mobility: 10,
    ..BALANCED
};

/// 対戦相手の一覧。強さの順に並べ、性格の違う相手を後に置く。
pub const ROSTER: &[Npc<Style>] = &[
    Npc::new("novice", Skill::new(1).slip(50).margin(20), BALANCED),
    Npc::new("casual", Skill::new(1).slip(15).margin(10), BALANCED),
    Npc::new("skilled", Skill::new(2).slip(5).margin(5), BALANCED),
    Npc::new("expert", Skill::new(3), BALANCED),
    Npc::new("master", Skill::new(4), BALANCED),
    Npc::new("greedy", Skill::new(3), GREEDY),
    Npc::new("cornerer", Skill::new(3), CORNERS),
    Npc::new("binder", Skill::new(3), BINDING),
];

impl Bot<Rules> for Npc<Style> {
    fn choose(&mut self, rng: &mut Rng, sight: &Sight<'_, Rules>) -> Option<Command> {
        let node = Node::new(sight.view(), &self.style)?;
        let at = self.skill.choose(rng, &node)??;
        Some(Command::Place { at })
    }
}

/// 終局の石の差に掛ける重み(升の重みの合計より大きい)。
const FINAL: i32 = 1000;

/// 先読みに使う軽い局面。手の `None` はパス。
struct Node<'a> {
    board: Board,
    side: Side,
    style: &'a Style,
}

impl<'a> Node<'a> {
    /// 決着の後は `None`。
    fn new(state: &Reversi, style: &'a Style) -> Option<Self> {
        state.end.is_none().then(|| Node {
            board: state.board.clone(),
            side: state.turn,
            style,
        })
    }

    /// 自分の石の重みの合計から、相手の分を引いた値。
    fn diff(&self, weight: impl Fn(Square) -> i32) -> i32 {
        Board::squares()
            .map(|at| match self.board.at(at) {
                Some(s) if s == self.side => weight(at),
                Some(_) => -weight(at),
                None => 0,
            })
            .sum()
    }
}

impl Position for Node<'_> {
    type Move = Option<Square>;

    fn moves(&self) -> Vec<Option<Square>> {
        self.board.moves(self.side).into_iter().map(Some).collect()
    }

    fn play(&self, mv: &Option<Square>) -> Self {
        let board = match *mv {
            Some(at) => {
                let flips = self.board.flips(self.side, at);
                self.board.placed(self.side, at, &flips)
            }
            None => self.board.clone(),
        };
        Node {
            board,
            side: self.side.other(),
            style: self.style,
        }
    }

    fn score(&self) -> i32 {
        let count = |side| self.board.moves(side).len() as i32;
        let Style {
            corner,
            mobility,
            discs,
        } = *self.style;
        let moves = match mobility {
            0 => 0,
            _ => mobility * (count(self.side) - count(self.side.other())),
        };
        moves + self.diff(|at| discs + corner * weight(at) / 100)
    }

    fn look(&self, depth: u32, _ply: u32) -> Look<Option<Square>> {
        let moves = self.moves();
        if !moves.is_empty() {
            return match depth {
                0 => Look::Score(self.score()),
                _ => Look::Moves(moves),
            };
        }
        if self.board.can_move(self.side.other()) {
            return Look::Forced(vec![None]);
        }
        Look::Score(FINAL * self.diff(|_| 1))
    }
}

/// 升の重み(隅 = 100)。隅は返されないので高く、隅を相手に渡しやすい隣は低い。
fn weight(at: Square) -> i32 {
    let (x, y) = at.xy();
    // 近いほうの端からの距離
    match (x.min(7 - x), y.min(7 - y)) {
        (0, 0) => 100,
        (1, 1) => -40,
        (0, 1) | (1, 0) => -15,
        (0, _) | (_, 0) => 8,
        _ => 0,
    }
}
