//! Opponents as data: strength ([`Skill`]) and a named entry in the table of opponents ([`Npc`]).

use omochabox::Rng;

use crate::search::{self, Position};

/// How strong a bot is. Make weaker opponents by weakening these, not by writing another way of thinking.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Skill {
    depth: u32,
    slip: u32,
    margin: i32,
}

impl Skill {
    /// Reads `depth` moves ahead, counting both sides and the bot's own move (1 looks only at the position right after its
    /// own move). 0 is treated as 1. It makes no mistakes until [`slip`](Self::slip) or [`margin`](Self::margin) is set.
    pub const fn new(depth: u32) -> Self {
        Self {
            depth: if depth == 0 { 1 } else { depth },
            slip: 0,
            margin: 0,
        }
    }

    /// Plays any of the legal moves ([`Position::moves`]) without thinking, `percent` times out of 100.
    pub const fn slip(mut self, percent: u32) -> Self {
        self.slip = percent;
        self
    }

    /// Chooses at random among the moves whose score is within `margin` of the best (in the unit of your scores). Larger is
    /// weaker and less predictable. 0 chooses only among the best moves.
    pub const fn margin(mut self, margin: i32) -> Self {
        self.margin = if margin < 0 { 0 } else { margin };
        self
    }

    /// Chooses a move for the side to move, or `None` if there is none.
    pub fn choose<P: Position>(&self, rng: &mut Rng, position: &P) -> Option<P::Move> {
        let mut moves = position.moves();
        // 間違いは合法手の全部から選ぶ(`look` が読む手を絞っていても)
        if moves.len() < 2 || rng.below(100) >= u64::from(self.slip) {
            moves = search::root(position, self.depth);
            if moves.len() > 1 {
                moves = search::rate(position, moves, self.depth, self.margin)
                    .into_iter()
                    .map(|(mv, _)| mv)
                    .collect();
            }
        }
        if moves.is_empty() {
            return None;
        }
        let i = rng.index(moves.len());
        Some(moves.swap_remove(i))
    }
}

/// An opponent: a name, a strength and a style.
///
/// `S` is your game's own type for what the bot values, such as the weights of its score. List the opponents in a table, and
/// implement [`Bot`](crate::Bot) once for `Npc<S>`; the screen and the tests that measure strength use the same table.
///
/// A style changes the strength as well, so measure each new opponent (`omochabox_runtime::testing::Matchup`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Npc<S> {
    /// The name, such as `novice`
    pub name: &'static str,
    /// The strength
    pub skill: Skill,
    /// What it values
    pub style: S,
}

impl<S> Npc<S> {
    /// Makes an opponent.
    pub const fn new(name: &'static str, skill: Skill, style: S) -> Self {
        Self { name, skill, style }
    }
}
