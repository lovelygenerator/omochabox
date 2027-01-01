//! 役割ごとの見え方。遊び手・画面・`show` はここだけを見る。

use super::{Auction, Lot, Phase, Seat};

/// 役割(`omochabox::Visibility::Role`): 観戦者と各席。審判は役割に含めない(`None`)。
/// 名前は `spectator` / `p1`〜`p5`(台本の `#!as`・CLI の `--as`・`Status::awaiting_from` と同じ表記)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "役割")]
pub enum Role {
    /// 観戦者(公開の情報だけ)
    Spectator,
    /// 席(公開の情報と自分の入札・自分の品の値打ち)
    Seat(Seat),
}

/// 1つの席の見え方。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SeatView {
    /// 席
    pub seat: Seat,
    /// 所持金(払った額は全員に見えるので公開)
    pub coins: u32,
    /// 落札した品の見積もりと値打ち(値打ちは本人と審判だけ。ほかは `None`)
    pub won: Vec<(u8, Option<u8>)>,
    /// 入札したか
    pub has_bid: bool,
    /// 入札額(本人と審判だけ)
    pub bid: Option<u32>,
    /// 合計(本人と審判だけ。決着の後は全員)
    pub total: Option<u32>,
}

/// ある役割から見た状態。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct View {
    /// 局面
    pub phase: Phase,
    /// 人数
    pub players: u8,
    /// 回
    pub round: u8,
    /// 今の品の見積もり
    pub estimate: Option<u8>,
    /// 人数の内の席
    pub seats: Vec<SeatView>,
}

/// 役割 `role` から見た状態(`None` は審判)。
pub fn view(state: &Auction, role: Option<Role>) -> View {
    let sees = |seat: Seat| match role {
        None => true,
        Some(Role::Seat(s)) => s == seat,
        Some(Role::Spectator) => false,
    };
    let finished = state.phase == Phase::Finished;
    let seats = state
        .seats()
        .map(|seat| {
            let i = seat.index();
            let own = sees(seat);
            SeatView {
                seat,
                coins: state.coins[i],
                won: state.won[i]
                    .iter()
                    .map(|l: &Lot| (l.estimate, own.then_some(l.value)))
                    .collect(),
                has_bid: state.bids[i].is_some(),
                bid: state.bids[i].filter(|_| own),
                total: (own || finished).then(|| state.total(seat)),
            }
        })
        .collect();
    View {
        phase: state.phase,
        players: state.players,
        round: state.round,
        estimate: state.lot.map(|l| l.estimate),
        seats,
    }
}
