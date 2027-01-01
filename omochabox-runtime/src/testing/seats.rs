//! 役割ごとの遊び手([`RolePolicy`])と、それを席に並べて1つの遊び手にする [`Seats`]。

use std::collections::VecDeque;

use omochabox::{Observe, RuleSet};

use super::{Policy, Rng};

/// 役割ごとの遊び手: その役割から見た状態([`Observe::view`])と、その役割に見えたイベント
/// ([`omochabox::Visibility::event_as`])だけを見て、次のコマンドを選ぶ。
///
/// 状態全体を受け取らないので、相手の伏せた札・山の順・乱数の未来を使えない(人の遊び方の代わりになる)。
/// `None` は「今は出さない」。乱数は渡された `Rng` だけから引く(決定論のため)。
/// `FnMut(&mut Rng, &Role, &View) -> Option<Command>` は、そのまま役割ごとの遊び手として使える。
pub trait RolePolicy<R: Observe> {
    /// 役割 `role` から見た状態 `view` と、前に選んでから見えたイベント `seen`(古い順)を見て選ぶ。
    fn choose(
        &mut self,
        rng: &mut Rng,
        role: &R::Role,
        view: &R::View,
        seen: &[R::Event],
    ) -> Option<R::Command>;

    /// シードごとの実行の最初に呼ばれる([`Policy::reset`] と同じ)。
    fn reset(&mut self) {}
}

impl<R, F> RolePolicy<R> for F
where
    R: Observe,
    F: FnMut(&mut Rng, &R::Role, &R::View) -> Option<R::Command>,
{
    fn choose(
        &mut self,
        rng: &mut Rng,
        role: &R::Role,
        view: &R::View,
        _seen: &[R::Event],
    ) -> Option<R::Command> {
        self(rng, role, view)
    }
}

struct Seat<'a, R: Observe> {
    role: R::Role,
    policy: Box<dyn RolePolicy<R> + 'a>,
    /// 前に選んでから見えたイベント
    seen: VecDeque<R::Event>,
}

/// 役割ごとの遊び手を席に並べ、1つの遊び手([`Policy`])にする。`Fuzz::policy` に渡す。
///
/// - 誰に聞くか: 進行の状態(`#[rule(status)]`)が入力待ちで待っている役割の名前があれば、その役割だけ。
///   なければ(進行中・名前のない入力待ち)座っている全員。聞く順は乱数で決めた席から1周し、最初に
///   コマンドを選んだ席の手を使う。全員が `None` なら1ステップ進める
/// - 各席には、その役割から見た状態と、その役割に見えたイベントだけを渡す(審判の視点は渡さない)
/// - 座っている役割のコマンドかは [`Observe::may_issue`] で確かめ、出してはいけないコマンドを選んだら失敗する
///   (遊び手の誤りを早く見つける)
///
/// ```ignore
/// let seats = Seats::<Rules>::new()
///     .seat(Role::Seat(Seat::P1), greedy)
///     .seat(Role::Seat(Seat::P2), |rng: &mut Rng, role: &Role, v: &View| random(rng, role, v));
/// Fuzz::<Rules>::new().policy(seats).stop_on_finished().run();
/// ```
pub struct Seats<'a, R: Observe> {
    seats: Vec<Seat<'a, R>>,
}

impl<R: Observe> Default for Seats<'_, R> {
    fn default() -> Self {
        Self { seats: Vec::new() }
    }
}

impl<'a, R: Observe> Seats<'a, R> {
    /// 誰も座っていない並び。
    pub fn new() -> Self {
        Self::default()
    }

    /// 役割 `role` の席に遊び手を座らせる(座らせた順が席の順)。
    pub fn seat(mut self, role: R::Role, policy: impl RolePolicy<R> + 'a) -> Self {
        self.seats.push(Seat {
            role,
            policy: Box::new(policy),
            seen: VecDeque::new(),
        });
        self
    }

    /// 座っている役割(席の順)
    pub fn roles(&self) -> Vec<R::Role> {
        self.seats.iter().map(|s| s.role.clone()).collect()
    }

    /// 聞く席の番号(席の順)。
    fn asked(&self, state: &R::State) -> Vec<usize> {
        let all = || (0..self.seats.len()).collect();
        if !R::HAS_STATUS {
            return all();
        }
        let status = R::status(state);
        let names = status.awaiting_roles();
        if names.is_empty() {
            return all();
        }
        (0..self.seats.len())
            .filter(|&i| {
                let name = self.seats[i].role.to_string();
                names.contains(&name)
            })
            .collect()
    }
}

impl<R: Observe> Policy<R> for Seats<'_, R>
where
    R::Event: Clone,
{
    fn choose(&mut self, rng: &mut Rng, state: &R::State) -> Option<R::Command> {
        let asked = self.asked(state);
        if asked.is_empty() {
            return None;
        }
        let first = rng.below(asked.len() as u64) as usize;
        for k in 0..asked.len() {
            let seat = &mut self.seats[asked[(first + k) % asked.len()]];
            let view = R::view(state, Some(&seat.role));
            let seen: Vec<R::Event> = seat.seen.drain(..).collect();
            if let Some(command) = seat.policy.choose(rng, &seat.role, &view, &seen) {
                assert!(
                    R::may_issue(&command, &seat.role),
                    "役割 {} の遊び手が、出してはいけないコマンド {} を選んだ",
                    seat.role,
                    R::format_command(&command),
                );
                return Some(command);
            }
        }
        None
    }

    fn reset(&mut self) {
        for seat in &mut self.seats {
            seat.seen.clear();
            seat.policy.reset();
        }
    }

    fn observe(&mut self, _state: &R::State, events: &[R::Event]) {
        for seat in &mut self.seats {
            seat.seen.extend(
                events
                    .iter()
                    .filter_map(|e| R::event_as(e, Some(&seat.role))),
            );
        }
    }

    /// 仕込みから出たイベントは審判だけのもの(ログの `--as`・`net::Host` と同じ)なので、どの席にも渡さない。
    fn observe_staged(&mut self, _state: &R::State, _events: &[R::Event]) {}
}

/// 役割 `role` から見たイベントの列(見えないものは除き、伏せた値は伏せたまま)。
/// 手書きのテスト・画面で、役割ごとのイベントを作るとき。
pub fn seen_by<R: Observe>(events: &[R::Event], role: Option<&R::Role>) -> Vec<R::Event>
where
    R::Event: Clone,
{
    events.iter().filter_map(|e| R::event_as(e, role)).collect()
}

impl<R: RuleSet + Observe> Seats<'_, R> {
    /// 座っている席の数
    pub fn len(&self) -> usize {
        self.seats.len()
    }

    /// 誰も座っていなければ `true`
    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }
}
