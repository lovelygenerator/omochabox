//! テストで共有する操作の生成と遊び手(SPEC 11 章・1.1)。

#![allow(dead_code)]

use omochabox_runtime::testing::{Policy, Rng};
use tutorial_auction::auction::rules::{Command, Rules};
use tutorial_auction::auction::{view, Auction, Phase, Role, Seat, View, MAX_PLAYERS};

/// 11 章のランダムな操作: 人数の外の席・2回目・所持金を超える額も混ぜて `bid` を出す。`start` はまれに。
pub fn random(rng: &mut Rng, _: &Auction) -> Command {
    if rng.below(40) == 0 {
        return Command::Start {
            players: rng.below(7) as u8,
            seed: rng.below(100),
        };
    }
    let amount = match rng.below(10) {
        0..=2 => 0,
        3 => 31 + rng.below(5) as u32,
        _ => rng.below(14) as u32,
    };
    Command::Bid {
        seat: Seat(rng.below(u64::from(MAX_PLAYERS)) as u8),
        amount,
    }
}

/// 入札の仕方。どれも**自分の見え方(`view`)だけ**から決める(他人の入札額は見えない)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strategy {
    /// 0〜(見積もり + 3)からでたらめに
    Random,
    /// 見積もりそのまま
    Honest,
    /// 見積もりの半分
    Modest,
}

impl Strategy {
    /// 席 `seat` の見え方から出す額(所持金まで)。
    pub fn amount(self, rng: &mut Rng, v: &View, seat: Seat) -> u32 {
        let est = u32::from(v.estimate.expect("入札を待っている間は品がある"));
        let want = match self {
            Strategy::Random => rng.below(u64::from(est) + 4) as u32,
            Strategy::Honest => est,
            Strategy::Modest => est / 2,
        };
        want.min(v.seats[seat.index()].coins)
    }
}

/// 席ごとの遊び手を1つにまとめる(人数 = 並べた数)。入札していない席のどれから出すかは乱数で決める。
pub struct Table(pub Vec<Strategy>);

impl Policy<Rules> for Table {
    fn choose(&mut self, rng: &mut Rng, s: &Auction) -> Option<Command> {
        match s.phase {
            Phase::Ready => Some(Command::Start {
                players: self.0.len() as u8,
                seed: rng.below(1000),
            }),
            Phase::Finished => None,
            Phase::Bidding => {
                let waiting = s.waiting();
                if waiting.is_empty() {
                    return None; // 全員が入札した。ステップで開く
                }
                let seat = rng.pick(&waiting);
                let v = view(s, Some(Role::Seat(seat)));
                let amount = self.0[seat.index()].amount(rng, &v, seat);
                Some(Command::Bid { seat, amount })
            }
        }
    }
}
