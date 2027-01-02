//! 探索が総当たりと同じ値を返すこと、強さの指定が効くこと、見え方だけが渡ることを確かめる。

use omochabox::{Observe, Outcome, Rng, RuleSet, Scope, Visibility};
use omochabox_bot::search::{self, LIMIT, MAX_PLY};
use omochabox_bot::{ask, Bot, Look, Npc, Position, Sight, Skill};

/// 乱数で決まる木。`depth` を使わない手・立ち止まれる局面も混ぜる。
#[derive(Clone)]
struct Tree(u64);

impl Tree {
    fn roll(&self, salt: u64, n: u64) -> u64 {
        Rng::new(self.0 ^ salt.wrapping_mul(0x9E37_79B9)).below(n)
    }
}

impl Position for Tree {
    type Move = u64;
    fn moves(&self) -> Vec<u64> {
        (0..self.roll(1, 5)).collect()
    }
    fn play(&self, mv: &u64) -> Self {
        Tree(Rng::new(self.0.wrapping_add(mv + 1)).next_u64())
    }
    fn score(&self) -> i32 {
        self.roll(2, 21) as i32 - 10
    }
    fn look(&self, depth: u32, ply: u32) -> Look<u64> {
        let moves = self.moves();
        match self.roll(3, 8) {
            _ if moves.is_empty() => Look::Score(self.score()),
            0 if ply < 6 => Look::Forced(moves),
            1..=4 if depth == 0 && ply < 7 => Look::Stand(self.score()),
            _ if depth == 0 => Look::Score(self.score()),
            _ => Look::Moves(moves),
        }
    }
    fn noisy(&self) -> Vec<u64> {
        self.moves().into_iter().take(2).collect()
    }
}

/// 打ち切りのない総当たり。
fn plain(p: &Tree, depth: u32, ply: u32) -> i32 {
    let (moves, depth, floor) = match p.look(depth, ply) {
        Look::Score(v) => return v,
        Look::Moves(m) => (m, depth.saturating_sub(1), None),
        Look::Forced(m) => (m, depth, None),
        Look::Stand(v) => (p.noisy(), depth, Some(v)),
    };
    let values = moves.iter().map(|m| -plain(&p.play(m), depth, ply + 1));
    values.chain(floor).max().unwrap()
}

#[test]
fn 探索は総当たりと同じ手と値を返す() {
    let mut compared = 0;
    for seed in 0..3000 {
        let p = Tree(seed);
        for (depth, margin) in [(1, 0), (2, 3), (3, 0), (4, 5)] {
            let all: Vec<(u64, i32)> = match p.look(depth, 0) {
                Look::Moves(m) | Look::Forced(m) => m
                    .into_iter()
                    .map(|m| (m, -plain(&p.play(&m), depth - 1, 1)))
                    .collect(),
                _ => Vec::new(),
            };
            let top = all.iter().map(|x| x.1).max().unwrap_or(0);
            let want: Vec<_> = all.into_iter().filter(|x| x.1 >= top - margin).collect();
            assert_eq!(search::best(&p, depth, margin), want, "{seed} {depth}");
            compared += want.len();
        }
    }
    assert!(compared > 5000);
}

/// 読みが終わらない局面と、大きすぎる値。
struct Endless;

impl Position for Endless {
    type Move = ();
    fn moves(&self) -> Vec<()> {
        vec![()]
    }
    fn play(&self, _: &()) -> Self {
        Endless
    }
    fn score(&self) -> i32 {
        i32::MIN
    }
    fn look(&self, _: u32, _: u32) -> Look<()> {
        Look::Forced(vec![()])
    }
}

#[test]
fn 読みが終わらない局面は上限で止まり_値は範囲に収まる() {
    let sign = if MAX_PLY % 2 == 0 { -1 } else { 1 };
    assert_eq!(search::best(&Endless, 1, i32::MAX), [((), sign * LIMIT)]);
}

/// 値が手の番号と同じ局面(1手で終わる)。
struct Flat(Option<i32>);

impl Position for Flat {
    type Move = i32;
    fn moves(&self) -> Vec<i32> {
        match self.0 {
            None => (0..10).collect(),
            Some(_) => Vec::new(),
        }
    }
    fn play(&self, mv: &i32) -> Self {
        Flat(Some(*mv))
    }
    fn score(&self) -> i32 {
        -self.0.unwrap_or(0)
    }
}

fn chosen(skill: Skill) -> Vec<i32> {
    let mut rng = Rng::new(7);
    let mut seen: Vec<i32> = (0..400)
        .filter_map(|_| skill.choose(&mut rng, &Flat(None)))
        .collect();
    assert_eq!(seen.len(), 400);
    seen.sort_unstable();
    seen
}

#[test]
fn 強さの指定で選ぶ手が変わる() {
    let kinds = |skill| {
        let mut v = chosen(skill);
        v.dedup();
        v
    };
    assert_eq!(kinds(Skill::new(1)), [9]);
    assert_eq!(kinds(Skill::new(0)), [9]);
    assert_eq!(kinds(Skill::new(3).margin(2)), [7, 8, 9]);
    assert_eq!(kinds(Skill::new(1).margin(-5)), [9]);
    assert_eq!(kinds(Skill::new(1).slip(100)).len(), 10);
    // 半分はでたらめ(そのうち 1/10 は偶然 9)なので、9 は 55% ほど
    let nines = chosen(Skill::new(1).slip(50));
    let nines = nines.iter().filter(|m| **m == 9).count();
    assert!((180..260).contains(&nines), "{nines}");
    assert_eq!(Skill::new(1).choose(&mut Rng::new(1), &Flat(Some(1))), None);
}

/// 2人が伏せた数を持つだけのルール。`view` は自分の数だけを見せる。
#[omochabox::rules]
pub mod hidden {
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Cards(pub [u32; 2]);
    #[derive(Debug, Clone, PartialEq)]
    pub enum Event {
        Said(u32),
    }
    pub type Outcome = omochabox::Outcome<Cards, Event>;

    #[rule(command)]
    pub fn say(state: Cards, n: u32) -> Outcome {
        Outcome::only_event(state, Event::Said(n))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Seat {
    P1,
    P2,
}

impl Visibility for hidden::Rules {
    type Role = Seat;
    fn roles(_: &hidden::Cards) -> Vec<Seat> {
        vec![Seat::P1, Seat::P2]
    }
    fn event_scope(_: &hidden::Event) -> Scope<Seat, hidden::Event> {
        Scope::All
    }
}

impl Observe for hidden::Rules {
    type View = u32;
    fn view(state: &hidden::Cards, role: Option<&Seat>) -> u32 {
        role.map_or(0, |r| state.0[*r as usize])
    }
}

/// 自分の数に癖の分を足して言う。
impl Bot<hidden::Rules> for Npc<u32> {
    fn choose(&mut self, _: &mut Rng, sight: &Sight<'_, hidden::Rules>) -> Option<hidden::Command> {
        let n = sight.view() + self.style;
        (*sight.role() == Seat::P2 && sight.seen().is_empty()).then_some(hidden::Command::Say { n })
    }
}

#[test]
fn 画面から聞くと席の見え方だけが渡る() {
    let state = hidden::Cards([10, 20]);
    let mut npc = Npc::new("adder", Skill::new(1), 3);
    let mut rng = Rng::new(1);
    assert!(ask::<hidden::Rules>(&mut npc, &mut rng, &state, &Seat::P1).is_none());
    let said = ask::<hidden::Rules>(&mut npc, &mut rng, &state, &Seat::P2).unwrap();
    let Outcome { events, .. } = hidden::Rules::handle(state, said);
    assert_eq!(events, [hidden::Event::Said(23)]);
}
