//! 対戦相手(SPEC 10 章)。読み方は共通の部品(`omochabox-bot`)で、ここに書くのは局面の点数・読む手の絞り方と相手の一覧だけ。
//!
//! 相手を増やすときは `ROSTER` に1行足す。強さ(`Skill`)と性格(`Style`)はどちらもデータ。

use omochabox::Rng;
use omochabox_bot::search::WIN;
use omochabox_bot::{Bot, Look, Npc, Position, Sight, Skill};
use omochabox_kit::Coord;

use crate::gomoku::board::AXES;
use crate::gomoku::rules::{Command, Rules};
use crate::gomoku::{Board, Gomoku, Point, Rule, Side};

/// 性格: 並びの点数の重み(%)。四と五の扱いは共通。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    /// 自分の並び
    pub own: i32,
    /// 相手の並び
    pub other: i32,
}

/// 自分の並びと相手の並びの両方を見る。
const BALANCED: Style = Style {
    own: 100,
    other: 100,
};
/// 自分の並びを伸ばす。
const BUILDING: Style = Style {
    own: 100,
    other: 30,
};
/// 相手の並びを止める。
const BLOCKING: Style = Style {
    own: 30,
    other: 100,
};

/// 対戦相手の一覧。強さの順に並べ、性格の違う相手を後に置く。
pub const ROSTER: &[Npc<Style>] = &[
    Npc::new("novice", Skill::new(1).slip(30).margin(60), BALANCED),
    Npc::new("casual", Skill::new(1).slip(10).margin(20), BALANCED),
    Npc::new("skilled", Skill::new(2).slip(2).margin(5), BALANCED),
    Npc::new("expert", Skill::new(4), BALANCED),
    Npc::new("builder", Skill::new(2), BUILDING),
    Npc::new("blocker", Skill::new(2), BLOCKING),
];

impl Bot<Rules> for Npc<Style> {
    fn choose(&mut self, rng: &mut Rng, sight: &Sight<'_, Rules>) -> Option<Command> {
        let node = Node::new(sight.view(), &self.style)?;
        let at = self.skill.choose(rng, &node)?;
        Some(Command::Place { at })
    }
}

/// 窓(続く5つの交点)に自分の石が n 個だけあるとき、そこに置く点数。
const ATTACK: [i32; 5] = [1, 10, 100, 1_000, 1_000_000];
/// 窓に相手の石が n 個だけあるとき、そこをふさぐ点数。
const DEFEND: [i32; 5] = [0, 8, 80, 800, 100_000];
/// この点数以上の交点があるときは、ほかの手を読まない(五を作るか、五を止めるか)。
const FORCED: i32 = 100_000;
/// 窓に片方の石が n 個だけあるときの、盤の評価。
const WINDOW: [i32; 5] = [0, 1, 10, 100, 1_000];
/// 1つの局面で読む手の数。
const WIDTH: usize = 10;
/// 決まった応手で伸ばすときの、読む手数の上限。
const MAX_PLY: u32 = 12;

/// 先読みに使う軽い局面。
struct Node<'a> {
    board: Board,
    rule: Rule,
    side: Side,
    /// 考えている側(性格は、この側から見た重み)
    me: Side,
    /// 直前の手で相手が五を作った
    lost: bool,
    style: &'a Style,
}

impl<'a> Node<'a> {
    /// 決着の後は `None`。
    fn new(state: &Gomoku, style: &'a Style) -> Option<Self> {
        state.end.is_none().then(|| Node {
            board: state.board.clone(),
            rule: state.rule,
            side: state.turn,
            me: state.turn,
            lost: false,
            style,
        })
    }

    /// 手番の側の並びと、相手の並びの重み(%)。
    fn weights(&self) -> (i32, i32) {
        let Style { own, other } = *self.style;
        if self.side == self.me {
            (own, other)
        } else {
            (other, own)
        }
    }

    /// 読む手。点数の高い順に `WIDTH` 個まで。五を作るか止めるかしかない局面では、その手だけ。
    fn candidates(&self) -> Look<Point> {
        let (own, other) = self.weights();
        let mut scored: Vec<(i32, Point, bool)> = Board::points()
            .filter(|&at| self.board.at(at).is_none())
            .map(|at| {
                let (attack, defend) = score(&self.board, self.side, at);
                let forced = attack + defend >= FORCED;
                (-(attack * own + defend * other) / 100, at, forced)
            })
            .collect();
        scored.sort();
        let legal = |at: Point| self.board.is_legal(self.rule, self.side, at);
        let forced: Vec<Point> = scored
            .iter()
            .filter(|s| s.2 && legal(s.1))
            .map(|s| s.1)
            .collect();
        if !forced.is_empty() {
            return Look::Forced(forced);
        }
        let moves = scored.iter().map(|s| s.1).filter(|&at| legal(at));
        // 始めの1手は、読まずに最も並びの多い中央に置く
        let width = if self.board == Board::default() {
            1
        } else {
            WIDTH
        };
        let moves: Vec<Point> = moves.take(width).collect();
        if moves.is_empty() {
            Look::Score(0)
        } else {
            Look::Moves(moves)
        }
    }

    /// 読み終わりの評価。全部の窓を数える。手番の側に四があれば勝ち、相手に四が2つあれば負けとみなす
    /// (見積もり。長連になる黒の四と、1か所で止まる2つの四は区別しない)。
    fn evaluate(&self, ply: i32) -> i32 {
        let weights = self.weights();
        let (mut own_sum, mut other_sum, mut fours) = (0, 0, [0, 0]);
        for at in Board::points() {
            for axis in AXES {
                let Some((black, white)) = window(&self.board, at.xy(), axis) else {
                    continue;
                };
                let (own, other) = match self.side {
                    Side::Black => (black, white),
                    Side::White => (white, black),
                };
                match (own, other) {
                    // 禁じ手ありの黒の長連は、窓が五つで埋まっても勝ちではない
                    (5, _) | (_, 5) => {}
                    // 次に置けるので、自分の並びを少し重くする
                    (n, 0) => {
                        own_sum += WINDOW[n] * 3 / 2;
                        fours[0] += i32::from(n == 4);
                    }
                    (0, n) => {
                        other_sum += WINDOW[n];
                        fours[1] += i32::from(n == 4);
                    }
                    _ => {}
                }
            }
        }
        match fours {
            [own, _] if own > 0 => WIN - ply - 1,
            [_, other] if other > 1 => ply + 2 - WIN,
            _ => (own_sum * weights.0 - other_sum * weights.1) / 100,
        }
    }
}

impl Position for Node<'_> {
    type Move = Point;

    fn moves(&self) -> Vec<Point> {
        Board::points()
            .filter(|&at| self.board.is_legal(self.rule, self.side, at))
            .collect()
    }

    fn play(&self, &at: &Point) -> Self {
        Node {
            board: self.board.placed(self.side, at),
            side: self.side.other(),
            lost: self.board.wins(self.rule, self.side, at),
            ..*self
        }
    }

    fn score(&self) -> i32 {
        self.evaluate(0)
    }

    fn look(&self, depth: u32, ply: u32) -> Look<Point> {
        if self.lost {
            return Look::Score(ply as i32 - WIN);
        }
        if depth == 0 || ply >= MAX_PLY {
            return Look::Score(self.evaluate(ply as i32));
        }
        self.candidates()
    }
}

/// `start` から `axis` の向きの窓にある、黒と白の石の数。盤からはみ出せば `None`。
fn window(board: &Board, start: (i32, i32), axis: (i32, i32)) -> Option<(usize, usize)> {
    // はみ出す窓は、先の端だけ見れば分かる
    board.look(start.0 + axis.0 * 4, start.1 + axis.1 * 4)?;
    let (mut black, mut white) = (0, 0);
    for n in 0..5 {
        match board.look(start.0 + axis.0 * n, start.1 + axis.1 * n)?.1 {
            Some(Side::Black) => black += 1,
            Some(Side::White) => white += 1,
            None => {}
        }
    }
    Some((black, white))
}

/// 空きの `at` に `side` が置く点数(伸ばす分・ふさぐ分)。`at` を含む窓を足す。
fn score(board: &Board, side: Side, at: Point) -> (i32, i32) {
    let (x, y) = at.xy();
    let (mut attack, mut defend) = (0, 0);
    for axis in AXES {
        for back in 0..5 {
            let start = (x - axis.0 * back, y - axis.1 * back);
            let Some((black, white)) = window(board, start, axis) else {
                continue;
            };
            let (own, other) = match side {
                Side::Black => (black, white),
                Side::White => (white, black),
            };
            if other == 0 {
                attack += ATTACK[own];
            }
            if own == 0 {
                defend += DEFEND[other];
            }
        }
    }
    (attack, defend)
}
