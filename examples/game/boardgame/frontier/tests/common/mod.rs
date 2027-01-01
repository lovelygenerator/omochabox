//! テストの共通の補助: コマンドを適用する、初期配置を決まった手順で終える、卓を作る、遊び手を包む。

#![allow(dead_code)]

use game_boardgame_frontier::bot::Builder;
use game_boardgame_frontier::frontier::rules::{Command, Rules};
use game_boardgame_frontier::frontier::{
    choices, view, waiting_for, Config, Event, Game, Layout, Phase, Role, Seat, View,
};
use omochabox::RuleSet;
use omochabox_runtime::testing::{Policy, Rng};

/// コマンドを適用して、状態とイベントを返す。
pub fn apply(game: Game, command: Command) -> (Game, Vec<Event>) {
    let out = Rules::handle(game, command);
    (out.state, out.events)
}

/// コマンドを適用し、無視されていないことを確かめる。
pub fn must(game: Game, command: Command) -> (Game, Vec<Event>) {
    let text = format!("{command:?}");
    let (game, events) = apply(game, command);
    assert!(
        !events.iter().any(|e| matches!(e, Event::Ignored { .. })),
        "{text} が無視された: {events:?}"
    );
    (game, events)
}

/// 初期配置を、選べる操作の先頭を選び続けて終える(決まった手順)。
pub fn finish_setup(mut game: Game) -> Game {
    while game.turn == 0 {
        let me = waiting_for(&game)[0];
        let first = choices(&view(&game, Some(Role::Seat(me))), me)
            .into_iter()
            .next()
            .expect("初期配置で置ける場所がある");
        game = must(game, first).0;
    }
    game
}

/// 4 人の初期配置を終え、p1 の Main にした卓(手札は空、銀行は各 20)。
pub fn main_p1(players: u8) -> Game {
    use game_boardgame_frontier::frontier::{Bundle, Config, Layout, Phase};
    let mut g = finish_setup(Game::new(Config {
        players,
        seed: 3,
        layout: Layout::Fixed,
        target: 10,
        max_turns: 0,
    }));
    for s in &mut g.seats {
        s.hand = Bundle::EMPTY;
    }
    g.bank = Bundle::each(20);
    g.phase = Phase::Main;
    g
}

/// 銀行から手札へ移す(資源の保存を保つ)。
pub fn give(g: &mut Game, seat: game_boardgame_frontier::frontier::Seat, cards: &str) {
    let cards: game_boardgame_frontier::frontier::Bundle = cards.parse().unwrap();
    g.bank = g.bank.minus(&cards);
    g.seats[seat.index()].hand = g.seats[seat.index()].hand.plus(&cards);
}

/// イベントの名前の並び。
pub fn names(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .map(|e| {
            let d = format!("{e:?}");
            d.split([' ', '{']).next().unwrap_or("").to_string()
        })
        .collect()
}

/// 人数 `players` の卓。盤は固定と無作為が半々、目標 10 点、上限 200 手番。
pub fn start(players: u8) -> impl FnMut(&mut Rng) -> Game {
    start_on(players, None)
}

/// 人数 `players` の卓。盤を `layout` に決める(`None` なら固定と無作為が半々)。目標 10 点、上限 200 手番。
/// 固定の盤では `Builder` の初期配置が毎回同じになるので、席の偏りは盤の種類別に見る。
pub fn start_on(players: u8, layout: Option<Layout>) -> impl FnMut(&mut Rng) -> Game {
    move |rng| {
        let seed = rng.next_u64();
        let layout = layout.unwrap_or_else(|| {
            if rng.chance(1, 2) {
                Layout::Fixed
            } else {
                Layout::Random
            }
        });
        Game::new(Config {
            players,
            seed,
            layout,
            target: 10,
            max_turns: 200,
        })
    }
}

/// 全員が `Builder` の卓。待っている席のうち、手を出す最初の席(席の順)が打つ。
/// 複数を待つとき(捨て札・申し出への答え)は、席の順に1人ずつ答える(順に依らないことは別のテストで確かめる)。
#[derive(Default)]
pub struct Builders;

impl Policy<Rules> for Builders {
    fn choose(&mut self, _: &mut Rng, state: &Game) -> Option<Command> {
        waiting_for(state)
            .into_iter()
            .find_map(|me| Builder::decide(&view(state, Some(Role::Seat(me))), me))
    }
}

/// 一部の席だけ `Builder`、ほかは `other` に任せる卓(作戦の比べ)。
pub struct Mixed<P> {
    pub builders: Vec<Seat>,
    pub other: P,
}

impl<P: Policy<Rules>> Policy<Rules> for Mixed<P> {
    fn reset(&mut self) {
        self.other.reset();
    }

    fn choose(&mut self, rng: &mut Rng, state: &Game) -> Option<Command> {
        let waiting = waiting_for(state);
        if let Some(c) = waiting
            .iter()
            .filter(|s| self.builders.contains(s))
            .find_map(|me| Builder::decide(&view(state, Some(Role::Seat(*me))), *me))
        {
            return Some(c);
        }
        if waiting.iter().any(|s| !self.builders.contains(s)) {
            return self.other.choose(rng, state);
        }
        None
    }
}

/// 卓の作戦(席ごとに割り当てる)。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// `Builder`
    Builder,
    /// 選べる操作(R-097)から無作為に選ぶ。列挙されない局面(捨て札など)は `Builder` に任せる
    Random,
    /// 計画カードを優先する。衛兵は使えるたびに使い(守備隊を狙う)、建てられなければ計画カードを買う。ほかは `Builder`
    Planner,
}

impl Style {
    pub const ALL: [Style; 2] = [Style::Builder, Style::Random];

    pub fn name(self) -> &'static str {
        match self {
            Style::Builder => "builder",
            Style::Random => "random",
            Style::Planner => "planner",
        }
    }
}

/// 席ごとに作戦を割り当てた卓。待っている席のうち、手を出す最初の席(席の順)が打つ。
pub struct Lineup {
    pub styles: Vec<Style>,
}

impl Lineup {
    /// 作戦の番号(`Style::ALL` の位置)の並びから作る。
    pub fn new(lineup: &[usize]) -> Self {
        Self::of(&Style::ALL, lineup)
    }

    /// 作戦の一覧 `styles` の番号の並びから作る。
    pub fn of(styles: &[Style], lineup: &[usize]) -> Self {
        Lineup {
            styles: lineup.iter().map(|&i| styles[i]).collect(),
        }
    }
}

impl Policy<Rules> for Lineup {
    fn choose(&mut self, rng: &mut Rng, state: &Game) -> Option<Command> {
        waiting_for(state).into_iter().find_map(|me| {
            let v = view(state, Some(Role::Seat(me)));
            match self.styles[me.index()] {
                Style::Builder => Builder::decide(&v, me),
                Style::Random => {
                    let options = choices(&v, me);
                    if options.is_empty() {
                        Builder::decide(&v, me)
                    } else {
                        Some(rng.pick(&options).clone())
                    }
                }
                Style::Planner => planner(&v, me),
            }
        })
    }
}

/// 計画カードを優先する遊び手(`Style::Planner`)。`Builder` の手を基に、衛兵と買い物を先にする。
pub fn planner(v: &View, me: Seat) -> Option<Command> {
    let base = Builder::decide(v, me)?;
    if !matches!(v.phase, Phase::BeforeRoll | Phase::Main) {
        return Some(base);
    }
    let options = choices(v, me);
    let guard = Command::Guard { seat: me };
    if options.contains(&guard) {
        return Some(guard);
    }
    let buy = Command::Buy { seat: me };
    let builds = matches!(base, Command::Town { .. } | Command::Camp { .. });
    if v.phase == Phase::Main && !builds && options.contains(&buy) {
        return Some(buy);
    }
    Some(base)
}
