//! lookahead: 先読みする遊び手に、乱数の未来を見せない(`Lookahead`・`Reseed`)。
//!
//! 題材はコイン当て。表か裏に賭け(`bet`)、次のステップでコインが投げられる。20 回で決着。
//! コインは状態の乱数で決まるので、状態を乱数ごと複製して先を試す遊び手には、次の目が見えてしまう。
//!
//! ルール集合の型に `omochabox::Reseed` を実装すると、`Lookahead::reseeded` が写しの乱数を
//! 別のシードに入れ替えて試せる。遊び手は「起こりうること」を試せるが、本当の次の目は分からない。
//! ルールの実行(台本・`Fuzz`・ランタイム)は `Reseed` を使わないので、実装しても結果は変わらない。

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

use omochabox::Rng;

/// 投げる回数。
pub const FLIPS: u32 = 20;

/// コインの面。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Side {
    /// 表
    Heads,
    /// 裏
    Tails,
}

/// 状態全体。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Coin {
    /// 始めたか
    pub started: bool,
    /// 次に賭ける面
    pub bet: Option<Side>,
    /// 投げた回数
    pub flips: u32,
    /// 当てた回数
    pub wins: u32,
    /// 乱数(コインの目)
    pub rng: Rng,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 始めた
    Started,
    /// 賭けた
    Bet { side: Side },
    /// 投げた
    Flipped { side: Side, won: bool },
    /// 効かなかった
    Ignored,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Coin, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 始める。
    #[rule(command)]
    pub fn start(state: Coin, seed: u64) -> Outcome {
        if state.started {
            return Outcome::only_event(state, Event::Ignored);
        }
        let s = Coin {
            started: true,
            rng: Rng::new(seed),
            ..Coin::default()
        };
        Outcome::only_event(s, Event::Started)
    }

    /// 次に投げる面に賭ける。
    #[rule(command)]
    pub fn bet(mut state: Coin, side: Side) -> Outcome {
        if !state.started || state.flips >= FLIPS {
            return Outcome::only_event(state, Event::Ignored);
        }
        state.bet = Some(side);
        Outcome::only_event(state, Event::Bet { side })
    }

    /// コインを投げる(乱数で面を決める)。
    #[rule(on_step, order = 10)]
    pub fn flip(mut state: Coin) -> Outcome {
        let side = if state.rng.chance(1, 2) {
            Side::Heads
        } else {
            Side::Tails
        };
        let won = state.bet == Some(side);
        state.flips += 1;
        state.wins += u32::from(won);
        state.bet = None;
        Outcome::only_event(state, Event::Flipped { side, won })
    }

    /// 始めてから 20 回投げるまで時間が進む。
    #[rule(step_when)]
    pub fn step_when(state: &Coin) -> bool {
        state.started && state.flips < FLIPS
    }

    /// 20 回で決着。当てた回数を属性に。
    #[rule(status)]
    pub fn status(state: &Coin) -> omochabox::Status {
        if state.flips >= FLIPS {
            omochabox::Status::finished("done").attr("wins", i64::from(state.wins))
        } else if state.started {
            omochabox::Status::Running
        } else {
            omochabox::Status::awaiting()
        }
    }
}

/// 状態の乱数(遊び手に見えてはいけない未来)を入れ替えられるようにする。
impl omochabox::Reseed for rules::Rules {
    fn reseed(state: &mut Coin, seed: u64) {
        state.rng = Rng::new(seed);
    }
}
