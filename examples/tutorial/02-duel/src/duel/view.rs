//! 役割ごとの見え方(SPEC 2 章「見え方」)。遊び手・画面・`show` はここだけを見る。

use super::{Card, Duel, Hand, Phase, Seat};

/// 役割(`omochabox::Visibility::Role`): 観戦者と各席。審判は役割に含めない(`None`)。
/// 名前は `spectator` / `p1` / `p2`(台本の `#!as`・CLI の `--as`・`Status::awaiting_from` と同じ表記)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "役割")]
pub enum Role {
    /// 観戦者(公開の情報だけ)
    Spectator,
    /// 席(公開の情報と自分の札)
    Seat(Seat),
}

/// 出した札の見え方。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Played {
    /// まだ出していない
    No,
    /// 出したが、札は見えない
    Hidden,
    /// 出した札が見える
    Shown(Card),
}

/// 1つの席の見え方。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SeatView {
    /// まだ開いていない札。自分(と審判)には手札、ほかの役割には 手札 + 伏せて出した札
    /// (開いた札は全員が見ているので、どの札が残っているかは公開の情報)
    pub unrevealed: Hand,
    /// 出した札
    pub played: Played,
    /// 得点
    pub score: u8,
}

/// ある役割から見た状態。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct View {
    /// 局面
    pub phase: Phase,
    /// 回
    pub round: u8,
    /// 今の賞品
    pub prize: Option<Card>,
    /// 持ち越し
    pub carry: u8,
    /// まだめくっていない賞品(集合は公開。順は誰にも見えない)
    pub prizes: Hand,
    /// 席(p1, p2)
    pub seats: [SeatView; 2],
}

/// 役割 `role` から見た状態(`None` は審判)。
pub fn view(state: &Duel, role: Option<Role>) -> View {
    let sees = |seat: Seat| match role {
        None => true,
        Some(Role::Seat(s)) => s == seat,
        Some(Role::Spectator) => false,
    };
    let seat_view = |seat: Seat| {
        let i = seat.index();
        let hand = state.hands[i];
        let (unrevealed, played) = match state.played[i] {
            None => (hand, Played::No),
            Some(c) if sees(seat) => (hand, Played::Shown(c)),
            Some(c) => (hand.with(c), Played::Hidden),
        };
        SeatView {
            unrevealed,
            played,
            score: state.scores[i],
        }
    };
    View {
        phase: state.phase,
        round: state.round,
        prize: state.prize,
        carry: state.carry,
        prizes: state.prizes,
        seats: [seat_view(Seat::P1), seat_view(Seat::P2)],
    }
}
