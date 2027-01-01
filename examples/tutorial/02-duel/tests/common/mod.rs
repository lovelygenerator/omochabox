//! テストで共有する操作の生成と遊び手(SPEC 11 章・1.1)。

#![allow(dead_code)]

use omochabox_runtime::testing::{Policy, Rng};
use tutorial_duel::duel::rules::{Command, Rules};
use tutorial_duel::duel::{view, Card, Duel, Phase, Role, Seat, View};

/// 11 章のランダムな操作: どちらかの席に、手札にない札や2回目も含めて `play` を出す。`start` はまれに。
pub fn random(rng: &mut Rng, _: &Duel) -> Command {
    if rng.below(30) == 0 {
        return Command::Start {
            seed: rng.below(100),
        };
    }
    Command::Play {
        seat: rng.pick(&Seat::BOTH),
        card: Card::new(rng.below(8) as u8 + 1).expect("1〜8"),
    }
}

/// 札の選び方。どれも**自分の見え方(`view`)だけ**から選ぶ(相手の伏せた札を見ない。SPEC 1.4)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strategy {
    /// 手札からでたらめに
    Random,
    /// 賞品と同じ数(なければいちばん近い数。同じ近さなら小さいほう)
    Match,
    /// 賞品 + 持ち越しが 6 以上なら最大の札、そうでなければ最小の札
    Greedy,
}

impl Strategy {
    /// 席 `seat` の見え方から出す札。
    pub fn choose(self, rng: &mut Rng, v: &View, seat: Seat) -> Card {
        let hand: Vec<Card> = v.seats[seat.index()].unrevealed.cards().collect();
        let prize = v.prize.expect("札を待っている間は賞品がある").value();
        match self {
            Strategy::Random => rng.pick(&hand),
            Strategy::Match => *hand
                .iter()
                .min_by_key(|c| (c.value().abs_diff(prize), c.value()))
                .expect("手札がある"),
            Strategy::Greedy => {
                if prize + v.carry >= 6 {
                    *hand.last().expect("手札がある")
                } else {
                    hand[0]
                }
            }
        }
    }
}

/// 2人の遊び手を1つにまとめる(台本・`Fuzz` は1つの入力から両方の席を動かす)。
/// 出していない席のどちらから出すかは乱数で決める(出す順が結果に効かないことも一緒に確かめる)。
pub struct Pair(pub [Strategy; 2]);

impl Policy<Rules> for Pair {
    fn choose(&mut self, rng: &mut Rng, s: &Duel) -> Option<Command> {
        match s.phase {
            Phase::Ready => Some(Command::Start {
                seed: rng.below(1000),
            }),
            Phase::Finished => None,
            Phase::Bidding => {
                let waiting = s.waiting();
                if waiting.is_empty() {
                    return None; // 2人とも出した。ステップで開く
                }
                let seat = rng.pick(&waiting);
                // 自分の見え方だけを渡す
                let v = view(s, Some(Role::Seat(seat)));
                let card = self.0[seat.index()].choose(rng, &v, seat);
                Some(Command::Play { seat, card })
            }
        }
    }
}
