//! Lookahead for games of two players who take turns, see everything, and win what the other loses (alpha-beta search).
//!
//! Implement [`Position`] for a light value with only what the search needs, such as the board and the side to move. The
//! state of the rules often holds more (a history, the events of the last move), and copying it at every move is slow.

/// A win, for scores. Subtract `ply` ([`Position::look`]) so that a faster win is worth more.
pub const WIN: i32 = 1_000_000;

/// Scores are cut to `-LIMIT..=LIMIT`.
pub const LIMIT: i32 = 1_000_000_000;

/// No position is read deeper than this, however often [`Look::Forced`] or [`Look::Stand`] extends the reading.
pub const MAX_PLY: u32 = 64;

/// A position to read ahead from. Every score is from the point of view of the side to move.
pub trait Position: Sized {
    /// A move
    type Move: Clone;

    /// The legal moves, or an empty list if the game is over. Putting likely good moves first makes the search faster and
    /// does not change the scores.
    fn moves(&self) -> Vec<Self::Move>;

    /// The position after a move, with the other side to move.
    fn play(&self, mv: &Self::Move) -> Self;

    /// How good the position looks for the side to move, without reading ahead. Also the result if the game is over.
    fn score(&self) -> i32;

    /// What to do at this position. `depth` is how many more moves to read, and `ply` how many were played since the
    /// position the bot is asked about.
    ///
    /// By default it reads the moves until `depth` is used up or there are no moves, and then takes the score. Override it
    /// for passes, for lines that must be read to the end, to prefer faster wins, or to read only the likely moves of a game
    /// that has too many.
    fn look(&self, depth: u32, ply: u32) -> Look<Self::Move> {
        let _ = ply;
        if depth == 0 {
            return Look::Score(self.score());
        }
        let moves = self.moves();
        if moves.is_empty() {
            Look::Score(self.score())
        } else {
            Look::Moves(moves)
        }
    }

    /// The moves to read after [`Look::Stand`], such as captures. By default there are none.
    fn noisy(&self) -> Vec<Self::Move> {
        Vec::new()
    }
}

/// What to do at a position ([`Position::look`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Look<M> {
    /// Stop here with this score (from the side to move)
    Score(i32),
    /// Read these moves, which uses one of the depth
    Moves(Vec<M>),
    /// Read these moves without using the depth: a pass, or the only answers to a threat
    Forced(Vec<M>),
    /// The side to move may stop here with this score or play one of [`Position::noisy`]. It lets the search finish an
    /// exchange of captures before it judges the position. The noisy moves are made only if the score does not settle it
    Stand(i32),
}

/// The moves within `margin` of the best, with their scores for the side to move, in the order of [`Position::moves`].
/// A `margin` of 0 gives all the best moves. `depth` is how many moves to read, counting the one to choose (at least 1).
pub fn best<P: Position>(position: &P, depth: u32, margin: i32) -> Vec<(P::Move, i32)> {
    rate(position, root(position, depth), depth, margin)
}

/// The moves to choose from.
pub(crate) fn root<P: Position>(position: &P, depth: u32) -> Vec<P::Move> {
    match position.look(depth.max(1), 0) {
        Look::Moves(moves) | Look::Forced(moves) => moves,
        Look::Score(_) | Look::Stand(_) => Vec::new(),
    }
}

pub(crate) fn rate<P: Position>(
    position: &P,
    moves: Vec<P::Move>,
    depth: u32,
    margin: i32,
) -> Vec<(P::Move, i32)> {
    let margin = margin.clamp(0, LIMIT);
    let depth = depth.max(1) - 1;
    let mut best = -LIMIT;
    let mut rated = Vec::new();
    for mv in moves {
        // 候補に残る値までは正しく求め、それより低い手は途中で打ち切る。打ち切った値は floor 以下になる
        let floor = (best - margin).max(-LIMIT) - 1;
        let score = -read(&position.play(&mv), depth, 1, -LIMIT - 1, -floor);
        if score > floor {
            best = best.max(score);
            rated.push((mv, score));
        }
    }
    rated.retain(|(_, score)| *score >= best - margin);
    rated
}

/// 手番の側から見た値(アルファ・ベータ法)。
fn read<P: Position>(position: &P, depth: u32, ply: u32, mut alpha: i32, beta: i32) -> i32 {
    let cut = |score: i32| score.clamp(-LIMIT, LIMIT);
    if ply >= MAX_PLY {
        return cut(position.score());
    }
    let (moves, depth) = match position.look(depth, ply) {
        Look::Score(score) => return cut(score),
        Look::Moves(moves) => (moves, depth.saturating_sub(1)),
        Look::Forced(moves) => (moves, depth),
        Look::Stand(score) => {
            alpha = alpha.max(cut(score));
            if alpha >= beta {
                return alpha;
            }
            (position.noisy(), depth)
        }
    };
    for mv in moves {
        alpha = alpha.max(-read(&position.play(&mv), depth, ply + 1, -beta, -alpha));
        if alpha >= beta {
            break;
        }
    }
    alpha
}
