use super::{event_kind, parallel, Coverage, Fixed, Fuzz, Lookahead, Op, Policy, Rng};
use omochabox::{Outcome, RuleSet};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Count(u64);

/// ルールの外の可変な状態。決定論を壊す例として使う(本物のルールでは書かない)。
static OUTSIDE: AtomicU64 = AtomicU64::new(0);

#[omochabox::rules]
pub mod pure {
    use super::*;

    #[rule(command)]
    pub fn add(state: Count, n: u64) -> Outcome<Count, u64> {
        Outcome::only_event(Count(state.0 + n), n)
    }

    #[rule(on_step, order = 1)]
    pub fn double(state: Count) -> Outcome<Count, u64> {
        Outcome::unchanged(Count(state.0 % 1000 * 2))
    }
}

#[omochabox::rules]
pub mod impure {
    use super::*;

    #[rule(command)]
    pub fn add(state: Count, n: u64) -> Outcome<Count, u64> {
        let outside = OUTSIDE.fetch_add(1, Ordering::Relaxed);
        Outcome::only_event(Count(state.0 + n + outside), n)
    }
}

/// ルールを2つに分けたゲーム。間の状態では「合計は偶数」が崩れる(奇数 → 1足して偶数に戻す)。
#[omochabox::rules]
pub mod split {
    use super::*;

    #[rule(command)]
    pub fn nop(state: Count) -> Outcome<Count, u64> {
        Outcome::unchanged(state)
    }

    #[rule(on_step, order = 1)]
    pub fn add_one(state: Count) -> Outcome<Count, u64> {
        Outcome::unchanged(Count(state.0 + 1))
    }

    #[rule(on_step, order = 2)]
    pub fn add_another(state: Count) -> Outcome<Count, u64> {
        Outcome::only_event(Count(state.0 + 1), 1)
    }
}

/// 台本の表記と読み取りがずれた引数(`Display` は `v3`、`FromStr` は数字だけ)。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Skewed(u64);

impl std::fmt::Display for Skewed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "v{}", self.0)
    }
}

impl std::str::FromStr for Skewed {
    type Err = std::num::ParseIntError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse().map(Skewed)
    }
}

#[omochabox::rules]
pub mod skewed {
    use super::*;

    #[rule(command)]
    pub fn put(state: Count, v: Skewed) -> Outcome<Count, u64> {
        Outcome::unchanged(Count(state.0 + v.0))
    }
}

#[test]
#[should_panic(expected = "does not round-trip through the one-line format")]
fn fuzz_は生成したコマンドが往復できないことを検出する() {
    omochabox::Lang::En.set();
    Fuzz::<skewed::Rules>::new()
        .seeds(1..=1)
        .command(|rng, _| skewed::Command::Put {
            v: Skewed(rng.below(10)),
        })
        .run();
}

#[test]
fn round_trip_を止めれば往復を確かめない() {
    Fuzz::<skewed::Rules>::new()
        .seeds(1..=1)
        .command(|rng, _| skewed::Command::Put {
            v: Skewed(rng.below(10)),
        })
        .round_trip(false)
        .run();
}

#[test]
fn assert_round_trip_は往復できるコマンドを通す() {
    super::assert_round_trip::<pure::Rules>(pure::Command::Add { n: 42 });
}

fn even(_: &Count, after: &Count, _: &[u64]) -> Result<(), String> {
    if after.0 % 2 == 0 {
        Ok(())
    } else {
        Err(format!("奇数です: {}", after.0))
    }
}

#[test]
#[should_panic(expected = "the invariant is broken")]
fn 既定ではルール1つごとに確かめるので_途中の状態の崩れを検出する() {
    omochabox::Lang::En.set();
    Fuzz::<split::Rules>::new()
        .seeds(1..=3)
        .command_chance(0, 1)
        .check(even)
        .run();
}

#[test]
fn ステップ単位で確かめると_ルールの間の状態は見ない() {
    let runs = Fuzz::<split::Rules>::new()
        .seeds(1..=3)
        .steps(10)
        .command_chance(0, 1)
        .check_each_rule(false)
        .check(even)
        .run();
    // 全ルールを順に適用した結果と同じ最終状態・イベントになる
    for run in &runs {
        assert_eq!(run.state, Count(20));
        assert_eq!(run.events.len(), 10);
        assert!(run.history.iter().skip(1).all(|h| h == "step"));
    }
}

#[test]
fn 純粋なルールは2回実行しても同じ結果になる() {
    let runs = Fuzz::<pure::Rules>::new()
        .seeds(1..=5)
        .command(|rng, _| pure::Command::Add { n: rng.below(10) })
        .run();
    assert_eq!(runs.len(), 5);
}

#[test]
#[should_panic(expected = "determinism is broken")]
fn ルールの外の状態に依存すると決定論の確認で失敗する() {
    omochabox::Lang::En.set();
    Fuzz::<impure::Rules>::new()
        .seeds(1..=1)
        .command(|rng, _| impure::Command::Add { n: rng.below(10) })
        .run();
}

#[test]
fn 決定論の確認は止められる() {
    Fuzz::<impure::Rules>::new()
        .seeds(1..=1)
        .determinism(false)
        .command(|rng, _| impure::Command::Add { n: rng.below(10) })
        .run();
}

#[test]
fn 同じシードなら同じ列になる() {
    let a: Vec<u64> = (0..5).map(|_| Rng::new(7).next_u64()).collect();
    let mut r1 = Rng::new(7);
    let mut r2 = Rng::new(7);
    assert!(a.windows(2).all(|w| w[0] == w[1]));
    for _ in 0..100 {
        assert_eq!(r1.next_u64(), r2.next_u64());
    }
}

#[test]
fn rangeは両端を含む() {
    let mut rng = Rng::new(1);
    let values: Vec<i64> = (0..500).map(|_| rng.range(-2, 2)).collect();
    assert_eq!(values.iter().min(), Some(&-2));
    assert_eq!(values.iter().max(), Some(&2));
}

#[test]
fn 遊び手は固定の手順を順に与え_尽きたらステップだけ進める() {
    let runs = Fuzz::<pure::Rules>::new()
        .seeds([1, 2])
        .steps(6)
        .command_chance(1, 1)
        .policy(Fixed::new([
            pure::Command::Add { n: 3 },
            pure::Command::Add { n: 4 },
        ]))
        .run();
    for run in runs {
        let commands: Vec<&String> = run
            .history
            .iter()
            .filter(|h| h.starts_with("Add"))
            .collect();
        assert_eq!(commands.len(), 2, "固定の2手だけ: {:?}", run.history);
        assert!(
            run.history.iter().any(|h| h == "double"),
            "尽きた後はステップ"
        );
    }
}

#[test]
fn 遊び手は状態を見てコマンドを選べる() {
    struct StopAtTen;
    impl Policy<pure::Rules> for StopAtTen {
        fn choose(&mut self, _rng: &mut Rng, state: &Count) -> Option<pure::Command> {
            (state.0 < 10).then_some(pure::Command::Add { n: 1 })
        }
    }
    let runs = Fuzz::<pure::Rules>::new()
        .seeds([7])
        .steps(30)
        .policy(StopAtTen)
        .run();
    assert!(runs[0].history.iter().any(|h| h == "double"));
}

#[test]
fn 乱数で選ぶ関数はそのまま遊び手になり_command_と同じ操作列になる() {
    let pick = |rng: &mut Rng, _: &Count| pure::Command::Add { n: rng.below(5) };
    let by_command = Fuzz::<pure::Rules>::new().seeds(1..=5).command(pick).run();
    // 遊び手の既定の確率は 1/1 なので、`command` の既定(1/2)にそろえて比べる
    let by_policy = Fuzz::<pure::Rules>::new()
        .seeds(1..=5)
        .command_chance(1, 2)
        .policy(pick)
        .run();
    for (a, b) in by_command.iter().zip(&by_policy) {
        assert_eq!(a.history, b.history);
        assert_eq!(a.state, b.state);
    }
}

#[test]
fn 決まった手順の後を遊び手に任せ_シードごとに最初から() {
    let pick = |_: &mut Rng, _: &Count| pure::Command::Add { n: 2 };
    let runs = Fuzz::<pure::Rules>::new()
        .seeds([1, 2])
        .steps(4)
        .policy(Fixed::new([pure::Command::Add { n: 7 }]).then(pick))
        .run();
    for run in &runs {
        let added: Vec<String> = run.commands.iter().map(|(_, c)| format!("{c:?}")).collect();
        assert_eq!(added[0], "Add { n: 7 }", "{}", run.history_text());
        assert!(added[1..].iter().all(|c| c == "Add { n: 2 }"));
    }
    assert!(
        runs[0].scenario().starts_with("add 7\n"),
        "{}",
        runs[0].scenario()
    );
}

#[test]
fn 遊び手の既定は毎手コマンドを選ばせる() {
    let pick = |_: &mut Rng, _: &Count| pure::Command::Add { n: 1 };
    let runs = Fuzz::<pure::Rules>::new()
        .seeds([3])
        .steps(20)
        .policy(pick)
        .run();
    assert_eq!(runs[0].commands.len(), 20, "{}", runs[0].history_text());
    assert!(!runs[0].history.iter().any(|h| h == "double"));
}

/// コマンドが2つある集合(生成漏れの検査の確認用)
#[omochabox::rules]
pub mod two {
    use super::*;

    #[rule(command)]
    pub fn add(state: Count, n: u64) -> Outcome<Count, u64> {
        Outcome::only_event(Count(state.0 + n), n)
    }

    #[rule(command)]
    pub fn reset(state: Count) -> Outcome<Count, u64> {
        let _ = state;
        Outcome::unchanged(Count(0))
    }
}

#[test]
#[should_panic(expected = "commands that were never generated")]
fn command_は全コマンドの生成漏れを検出する() {
    omochabox::Lang::En.set();
    Fuzz::<two::Rules>::new()
        .seeds([1])
        .steps(20)
        .command(|_, _| two::Command::Add { n: 1 }) // reset を作り忘れている
        .run();
}

#[test]
fn policy_は一部のコマンドだけを使っても生成漏れの検査をしない() {
    Fuzz::<two::Rules>::new()
        .seeds([1])
        .steps(20)
        .policy(|_: &mut Rng, _: &Count| two::Command::Add { n: 1 })
        .run();
}

#[test]
fn uncovered_で外したコマンドは生成漏れの検査に入らない() {
    // 始めの局面から出せないコマンドを外しても、生成関数の検査は残る
    Fuzz::<two::Rules>::new()
        .seeds([1])
        .steps(20)
        .command(|_, _| two::Command::Add { n: 1 })
        .uncovered(["reset"])
        .run();
}

#[test]
#[should_panic(expected = "uncovered: there is no command")]
fn uncovered_にない名前を書くと失敗する() {
    omochabox::Lang::En.set();
    let _ = Fuzz::<two::Rules>::new().uncovered(["rest"]);
}

#[test]
fn check_op_には直前の操作の種類が渡る() {
    // ルール1つごと(既定)なら Rule(名前)、ステップ単位なら Step、コマンドは Command
    let seen = std::cell::RefCell::new(Vec::new());
    Fuzz::<split::Rules>::new()
        .seeds([1])
        .steps(30)
        .command(|_, _| split::Command::Nop)
        .check_op(|op, _, _, _| {
            seen.borrow_mut().push(match op {
                Op::Command(split::Command::Nop) => "nop",
                Op::Rule(name) => name,
                Op::Step => "step",
            });
            Ok(())
        })
        .run();
    let seen = seen.into_inner();
    for name in ["nop", "add_one", "add_another"] {
        assert!(seen.contains(&name), "{name}: {seen:?}");
    }
    assert!(!seen.contains(&"step"));

    // ステップ単位なら、ルールの間の奇数を見ずに偶数の不変条件が成り立つ
    Fuzz::<split::Rules>::new()
        .seeds(1..=3)
        .steps(30)
        .check_each_rule(false)
        .command(|_, _| split::Command::Nop)
        .check_op(|op, before, after, events| match op {
            Op::Step => even(before, after, events),
            Op::Command(_) => (before == after)
                .then_some(())
                .ok_or_else(|| "nop が状態を変えた".to_string()),
            Op::Rule(name) => Err(format!("ステップ単位なのにルール {name}")),
        })
        .run();
}

/// 仕込みのコマンドがある集合
#[omochabox::rules]
pub mod staged {
    use super::*;

    #[rule(command)]
    pub fn add(state: Count, n: u64) -> Outcome<Count, u64> {
        Outcome::only_event(Count(state.0 + n), n)
    }

    #[rule(command, staging)]
    pub fn set(state: Count, n: u64) -> Outcome<Count, u64> {
        let _ = state;
        Outcome::unchanged(Count(n))
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Count) -> Outcome<Count, u64> {
        Outcome::unchanged(state)
    }
}

#[test]
fn 仕込みのコマンドは生成漏れの検査に入らない() {
    Fuzz::<staged::Rules>::new()
        .seeds([1])
        .steps(20)
        .command(|rng, _| staged::Command::Add { n: rng.below(3) })
        .run();
}

#[test]
fn 網羅の集計は複数の実行を足し合わせ_仕込みを除いて確かめる() {
    let a = Fuzz::<two::Rules>::new()
        .seeds([1])
        .policy(|_: &mut Rng, _: &Count| two::Command::Add { n: 1 })
        .run();
    let mut cover = Coverage::<two::Rules>::new();
    cover.add_runs(&a);
    assert_eq!(cover.missing_commands(), ["reset"]);
    let b = Fuzz::<two::Rules>::new()
        .seeds([1])
        .policy(Fixed::new([two::Command::Reset]))
        .run();
    cover.add_runs(&b).assert_all_commands();
    assert_eq!(cover.command_count("reset"), 1);

    let mut staged = Coverage::<staged::Rules>::new();
    staged.run_scenario("add 1\nstep 2\n").unwrap();
    staged.assert_all_commands();
}

#[test]
#[should_panic(expected = "labels that never appeared")]
fn ラベルの集計は出なかったものを教える() {
    omochabox::Lang::En.set();
    let runs = Fuzz::<pure::Rules>::new()
        .seeds(1..=3)
        .command(|rng, _| pure::Command::Add { n: rng.below(3) })
        .run();
    let mut cover = Coverage::<pure::Rules>::new().labeler(|n| Some(format!("add{n}")));
    cover.add_runs(&runs);
    assert!(cover.label_count("add2") > 0);
    cover.assert_labels(&["add0", "add1", "add9"]);
}

/// イベントが列挙のゲーム(種類の網羅の確かめ用)。
#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Added { n: u64 },
    Overflowed(u64),
    Reset,
}

#[omochabox::rules]
pub mod kinds {
    use super::*;

    #[rule(command)]
    pub fn add(state: Count, n: u64) -> Outcome<Count, Kind> {
        let total = state.0 + n;
        if total > 5 {
            return Outcome::only_event(Count(0), Kind::Overflowed(total));
        }
        Outcome::only_event(Count(total), Kind::Added { n })
    }

    #[rule(command)]
    pub fn reset(_state: Count) -> Outcome<Count, Kind> {
        Outcome::only_event(Count(0), Kind::Reset)
    }
}

#[test]
fn イベントの種類は_debug_表記の先頭の名前() {
    assert_eq!(event_kind(&Kind::Added { n: 3 }), "Added");
    assert_eq!(event_kind(&Kind::Overflowed(9)), "Overflowed");
    assert_eq!(event_kind(&Kind::Reset), "Reset");
}

#[test]
fn 網羅の集計はラベルの関数なしでイベントの種類を数える() {
    let runs = Fuzz::<kinds::Rules>::new()
        .seeds([1])
        .policy(Fixed::new([
            kinds::Command::Add { n: 4 },
            kinds::Command::Add { n: 4 },
        ]))
        .run();
    let mut cover = Coverage::<kinds::Rules>::new();
    cover.add_runs(&runs);
    assert_eq!(cover.event_count("Added"), 1);
    assert_eq!(cover.event_count("Overflowed"), 1);
    cover.run_scenario("reset\n").unwrap();
    cover.assert_events(&["Added", "Overflowed", "Reset"]);
}

#[test]
#[should_panic(expected = "kinds of events that never appeared: [\"Reset\"]")]
fn イベントの種類の集計は出なかったものを教える() {
    omochabox::Lang::En.set();
    let mut cover = Coverage::<kinds::Rules>::new();
    cover.add_events(&[Kind::Added { n: 1 }]);
    cover.assert_events(&["Added", "Reset"]);
}

#[test]
fn ステップを使わない設定では毎手コマンドを選び_選ばなければ終わる() {
    struct UpToFive;
    impl Policy<pure::Rules> for UpToFive {
        fn choose(&mut self, _rng: &mut Rng, state: &Count) -> Option<pure::Command> {
            (state.0 < 5).then_some(pure::Command::Add { n: 1 })
        }
    }
    let runs = Fuzz::<pure::Rules>::new()
        .seeds([3])
        .steps(100)
        .no_steps()
        .policy(UpToFive)
        .run();
    assert_eq!(runs[0].state, Count(5));
    assert_eq!(runs[0].steps, 0);
    assert!(runs[0].history.iter().all(|h| h != "double"));
}

#[test]
fn 条件を満たす最初のシードを探せて_操作列を台本にできる() {
    let mut fuzz = Fuzz::<pure::Rules>::new()
        .seeds(1..=50)
        .steps(6)
        .command(|rng, _| pure::Command::Add { n: rng.below(4) });
    let found = fuzz.find(|run| run.state.0 >= 10).expect("見つかる");
    assert!(found.state.0 >= 10);
    // 台本にして流し直すと同じ最後の状態になる
    let script = found.scenario();
    let log = crate::report::run::<crate::DebugText<pure::Rules>, _>(
        &format!("{script}show\n"),
        crate::ValueRuntime::<pure::Rules>::default(),
        crate::Format::Text,
    )
    .unwrap();
    assert!(
        log.contains(&format!("{:?}", found.state)),
        "{script}\n{log}"
    );
    assert!(fuzz.find(|run| run.state.0 > 1_000_000).is_none());
}

/// 乱数を状態に持つゲーム: `roll` で次の乱数の値(0〜99)を引いて足す。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Dice {
    total: u64,
    rng: omochabox::Rng,
}

#[omochabox::rules]
pub mod dice {
    use super::*;

    #[rule(command)]
    pub fn roll(mut state: Dice) -> Outcome<Dice, u64> {
        let n = state.rng.below(100);
        state.total += n;
        Outcome::only_event(state, n)
    }

    #[rule(on_step, order = 1)]
    pub fn tick(mut state: Dice) -> Outcome<Dice, u64> {
        state.total += 1;
        Outcome::unchanged(state)
    }
}

impl omochabox::Reseed for dice::Rules {
    fn reseed(state: &mut Dice, seed: u64) {
        state.rng = omochabox::Rng::new(seed);
    }
}

#[test]
fn 先読みは元の状態を変えず_コマンドとステップを試せる() {
    let start = Dice::default();
    let mut look = Lookahead::<dice::Rules>::new(&start);
    look.command(dice::Command::Roll).steps(3);
    assert_eq!(start, Dice::default());
    assert_eq!(look.steps_taken(), 3);
    assert_eq!(look.events().len(), 1);
    assert_eq!(look.state().total, look.events()[0] + 3);
}

#[test]
fn 乱数ごと複製した先読みには乱数の未来が見える() {
    let start = Dice {
        total: 0,
        rng: omochabox::Rng::new(42),
    };
    let mut look = Lookahead::<dice::Rules>::new(&start);
    look.command(dice::Command::Roll);
    let real = <dice::Rules as RuleSet>::handle(start, dice::Command::Roll);
    assert_eq!(look.events(), real.events.as_slice());
}

#[test]
fn 乱数を差し替えた先読みは_同じシードなら同じ未来_違うシードなら別の未来() {
    let start = Dice {
        total: 0,
        rng: omochabox::Rng::new(42),
    };
    let future = |seed| {
        let mut look = Lookahead::<dice::Rules>::reseeded(&start, seed);
        for _ in 0..8 {
            look.command(dice::Command::Roll);
        }
        look.events().to_vec()
    };
    let real: Vec<u64> = {
        let mut s = start.clone();
        (0..8)
            .map(|_| {
                let out = <dice::Rules as RuleSet>::handle(s.clone(), dice::Command::Roll);
                s = out.state;
                out.events[0]
            })
            .collect()
    };
    assert_eq!(future(7), future(7));
    assert_ne!(future(7), future(8));
    assert_ne!(future(7), real);
    // 差し替えは写しだけ。元の状態の乱数は変わらない
    assert_eq!(start.rng, omochabox::Rng::new(42));
}

#[test]
fn 条件まで進める先読みは_条件を満たした時点で止まる() {
    let mut look = Lookahead::<dice::Rules>::new(&Dice::default());
    assert!(look.step_until(100, |s, _| s.total >= 5));
    assert_eq!(look.steps_taken(), 5);
    assert!(!look.step_until(3, |s, _| s.total >= 1000));
    assert_eq!(look.into_state().total, 8);
}

#[test]
fn 先読みする遊び手を_乱数を差し替えて_決定論のまま流せる() {
    /// 引く前に「引いて得をするか」を先読みで確かめる遊び手(差し替えあり/なし)。
    struct Peek {
        reseed: bool,
    }
    impl Policy<dice::Rules> for Peek {
        fn choose(&mut self, rng: &mut Rng, state: &Dice) -> Option<dice::Command> {
            let mut look = if self.reseed {
                Lookahead::<dice::Rules>::reseeded(state, rng.next_u64())
            } else {
                Lookahead::<dice::Rules>::new(state)
            };
            look.command(dice::Command::Roll);
            (look.events()[0] >= 50).then_some(dice::Command::Roll)
        }
    }
    let rolls = |reseed| {
        Fuzz::<dice::Rules>::from_start(|rng| Dice {
            total: 0,
            rng: omochabox::Rng::new(rng.next_u64()),
        })
        .seeds(1..=20)
        .steps(30)
        .policy(Peek { reseed })
        .run()
        .iter()
        .flat_map(|r| r.events.clone())
        .collect::<Vec<u64>>()
    };
    // 未来が見える遊び手は、50 以上が出るときだけ引く
    let seen = rolls(false);
    assert!(
        !seen.is_empty() && seen.iter().all(|&n| n >= 50),
        "{seen:?}"
    );
    // 見えない遊び手は外れも引く(決定論の確認は Fuzz が2回流して行う)
    let blind = rolls(true);
    assert!(blind.iter().any(|&n| n < 50), "{blind:?}");
}

#[test]
fn driver_はコマンドとステップのイベントを返し_状態を持つ() {
    let mut d = super::Driver::<pure::Rules>::new(Count(0));
    assert_eq!(d.command(pure::Command::Add { n: 3 }), &[3]);
    assert!(d.step().is_empty());
    assert_eq!(d.state(), &Count(6));
    d.steps(2);
    assert_eq!(d.state(), &Count(24));
    assert_eq!(d.steps_taken(), 3);
    assert_eq!(d.take_events(), vec![3]);
    assert!(d.events().is_empty());
    d.state_mut().0 = 1;
    assert_eq!(d.into_state(), Count(1));
}

#[test]
#[should_panic(expected = "the invariant is broken: 奇数です")]
fn driver_は操作のたびに不変条件を確かめる() {
    omochabox::Lang::En.set();
    let mut d = super::Driver::<pure::Rules>::new(Count(0))
        .check(|_, _, after: &Count, _| even(&Count(0), after, &[]));
    d.command(pure::Command::Add { n: 2 });
    d.command(pure::Command::Add { n: 1 });
}

#[test]
fn driver_の検査は操作の種類を受け取る() {
    let mut seen = Vec::new();
    {
        let mut d = super::Driver::<pure::Rules>::new(Count(0)).check(|op, _, _, _| {
            seen.push(matches!(op, Op::Step));
            Ok(())
        });
        d.command(pure::Command::Add { n: 1 });
        d.step();
    }
    assert_eq!(seen, vec![false, true]);
}

#[test]
fn tally_は結果と属性の分布を数える() {
    omochabox::Lang::En.set();
    let mut t = super::Tally::new();
    t.count("clear").count("clear").count("defeat");
    for v in [5, 1, 9, 3] {
        t.value("score", v);
    }
    assert_eq!(t.get("clear"), 2);
    assert_eq!(t.get("none"), 0);
    assert_eq!(t.total(), 3);
    let s = t.stats("score").unwrap();
    assert_eq!((s.count, s.min, s.median, s.max, s.mean), (4, 1, 5, 9, 4));
    assert!(t.stats("turns").is_none());
    assert_eq!(
        t.to_string(),
        "clear 2 / defeat 1 (total 3)\n  score: min 1 / median 5 / max 9 / mean 4.50 (4 values)"
    );
}

#[test]
fn tally_record_は進行の状態を数え_merge_で足し合わせる() {
    omochabox::Lang::En.set();
    use omochabox::Status;
    let mut a = super::Tally::new();
    a.record(
        &Status::finished("clear")
            .attr("continue", 1)
            .attr("score", 10),
        Some("continue"),
    );
    a.record(&Status::Running, Some("continue"));
    let mut b = super::Tally::new();
    b.record(
        &Status::finished("gameover").attr("score", 3),
        Some("continue"),
    );
    a.merge(b);
    assert_eq!(a.get("clear continue=1"), 1);
    assert_eq!(a.get("gameover"), 1);
    assert_eq!(a.get(super::UNFINISHED), 1);
    assert_eq!(a.stats("score").unwrap().sum, 13);
    assert_eq!(
        a.stats("score").unwrap().to_string(),
        "min 3 / median 10 / max 10 / mean 6.50 (2 values)"
    );
}

#[test]
fn tally_of_は未決着を_unfinished_で数える() {
    let runs = Fuzz::<pure::Rules>::new()
        .seeds(1..=3)
        .steps(5)
        .command(|rng, _| pure::Command::Add { n: rng.below(5) })
        .run();
    let t = super::Tally::of(&runs);
    assert_eq!(t.get(super::UNFINISHED), 3);
}

#[test]
fn outcome_collect_into_は出来事を足して状態を返す() {
    let mut events = vec![1];
    let state = omochabox::Outcome {
        state: Count(5),
        events: vec![2, 3],
    }
    .collect_into(&mut events);
    assert_eq!(state, Count(5));
    assert_eq!(events, vec![1, 2, 3]);
}

#[test]
fn driver_line_は台本の1行を当てる() {
    let mut d = super::Driver::<pure::Rules>::new(Count(0));
    assert_eq!(d.lines(["add 3", "step", " add 1 "]), &[3, 1]);
    assert_eq!(d.state(), &Count(7));
}

#[test]
#[should_panic(expected = "cannot read `fly 1`")]
fn driver_line_は読めない行で止まる() {
    omochabox::Lang::En.set();
    super::Driver::<pure::Rules>::new(Count(0)).line("fly 1");
}

#[test]
fn commands_per_step_は1ステップの間のコマンドを上限で止める() {
    // 遊び手は毎回コマンドを返す(上限がなければステップが一度も来ない)
    let runs = Fuzz::<pure::Rules>::new()
        .seeds([1])
        .steps(30)
        .commands_per_step(2)
        .policy(|_: &mut Rng, _: &Count| pure::Command::Add { n: 1 })
        .run();
    let run = &runs[0];
    assert_eq!(run.steps, 10, "2手ごとに1ステップ");
    for tick in 0..run.steps {
        let n = run.commands.iter().filter(|(t, _)| *t == tick).count();
        assert_eq!(n, 2, "ステップ {tick} の前のコマンド");
    }
}

/// `Fuzz::run` の panic のメッセージを取り出す。
fn panic_message(f: impl FnOnce()) -> String {
    let payload =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).expect_err("panic するはずです");
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

fn at_most_ten(_: &Count, after: &Count, _: &[u64]) -> Result<(), String> {
    if after.0 <= 10 {
        Ok(())
    } else {
        Err(format!("10 を超えました: {}", after.0))
    }
}

/// 最小化した手順の行(先頭の2文字の字下げ)の数。`step N` は1行。
fn shrunk_lines(message: &str) -> Vec<String> {
    message
        .lines()
        .skip_while(|l| !l.starts_with("shrunk reproduction"))
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .map(|l| l.trim().to_string())
        .collect()
}

#[test]
fn 不変条件が崩れたら操作列を最小化した再現手順を添える() {
    omochabox::Lang::En.set();
    let message = panic_message(|| {
        Fuzz::<pure::Rules>::new()
            .seeds([7])
            .steps(200)
            .command(|rng, _| pure::Command::Add {
                n: rng.range(0, 3) as u64,
            })
            .check(at_most_ten)
            .run();
    });
    assert!(message.contains("the invariant is broken"), "{message}");
    assert!(message.contains("shrunk reproduction"), "{message}");
    assert!(
        message.contains("failure of the shrunk reproduction: 10 を超えました"),
        "{message}"
    );
    let lines = shrunk_lines(&message);
    // 10 を超えるには、足し算と倍(ステップ)を合わせて数手あれば足りる
    assert!(
        !lines.is_empty() && lines.len() <= 4,
        "{lines:?}\n{message}"
    );
    assert!(
        lines
            .iter()
            .all(|l| l.starts_with("add ") || l.starts_with("step ")),
        "{lines:?}"
    );
}

#[test]
fn 最小化した手順を流し直すと同じように崩れる() {
    omochabox::Lang::En.set();
    let message = panic_message(|| {
        Fuzz::<pure::Rules>::new()
            .seeds([3])
            .steps(200)
            .command(|rng, _| pure::Command::Add {
                n: rng.range(0, 3) as u64,
            })
            .check(at_most_ten)
            .run();
    });
    let mut state = Count::default();
    let mut broke = false;
    for line in shrunk_lines(&message) {
        if let Some(n) = line.strip_prefix("step ") {
            for _ in 0..n.parse::<u64>().unwrap() {
                state = pure::Rules::step(state).state;
                broke |= state.0 > 10;
            }
        } else {
            state = pure::Rules::handle(state, pure::Rules::parse_line(&line).unwrap()).state;
            broke |= state.0 > 10;
        }
    }
    assert!(broke, "{message}");
}

#[test]
fn ルールの間で崩れたときはステップのルール名を添える() {
    omochabox::Lang::En.set();
    let message = panic_message(|| {
        Fuzz::<split::Rules>::new()
            .seeds([1])
            .command_chance(1, 2)
            .check(even)
            .run();
    });
    assert_eq!(shrunk_lines(&message), ["step 1"], "{message}");
    assert!(
        message.contains("(operation: step (rule add_one))"),
        "{message}"
    );
}

#[test]
fn shrink_false_なら最小化しない() {
    omochabox::Lang::En.set();
    let message = panic_message(|| {
        Fuzz::<pure::Rules>::new()
            .seeds([7])
            .steps(200)
            .command(|rng, _| pure::Command::Add {
                n: rng.range(0, 3) as u64,
            })
            .check(at_most_ten)
            .shrink(false)
            .run();
    });
    assert!(message.contains("the invariant is broken"), "{message}");
    assert!(!message.contains("shrunk"), "{message}");
}

#[test]
fn trace_は開始時とステップごとに値を記録する() {
    // 1 を足してからステップ(2倍)を2回: 0 → 1 → 2 → 4
    let runs = Fuzz::<pure::Rules>::new()
        .seeds([1])
        .steps(3)
        .policy(Fixed::new([pure::Command::Add { n: 1 }]))
        .trace(|s: &Count| vec![s.0 as i64, 3])
        .run();
    assert_eq!(runs[0].trace, vec![vec![0, 3], vec![2, 3], vec![4, 3]]);
    let mut tally = super::Tally::new();
    tally.swings(&runs, 0);
    assert_eq!(tally.stats("lead_changes").unwrap().max, 1);
}

#[test]
fn trace_はステップを使わない設定ではコマンドごとに記録する() {
    struct UpToTwo;
    impl Policy<pure::Rules> for UpToTwo {
        fn choose(&mut self, _rng: &mut Rng, state: &Count) -> Option<pure::Command> {
            (state.0 < 2).then_some(pure::Command::Add { n: 1 })
        }
    }
    let runs = Fuzz::<pure::Rules>::new()
        .seeds([1])
        .no_steps()
        .policy(UpToTwo)
        .trace(|s: &Count| vec![s.0 as i64])
        .run();
    assert_eq!(runs[0].trace, vec![vec![0], vec![1], vec![2]]);
}

#[test]
fn trace_を指定しなければ記録しない() {
    let runs = Fuzz::<pure::Rules>::new().seeds([1]).steps(3).run();
    assert!(runs[0].trace.is_empty());
}

#[test]
fn 選択の幅はコマンドの使用回数と無効操作と有効手の数を数える() {
    omochabox::Lang::En.set();
    // add 0 は無効(イベント 0)、add 1 は有効。reset は使わない
    let runs = Fuzz::<two::Rules>::new()
        .seeds([1, 2])
        .no_steps()
        .policy(Fixed::new([
            two::Command::Add { n: 1 },
            two::Command::Add { n: 0 },
            two::Command::Add { n: 1 },
        ]))
        .options(|s: &Count| if s.0 == 0 { 1 } else { 3 })
        .ignored(|ev: &[u64]| ev == [0])
        .run();
    assert_eq!(runs[0].options, vec![1, 3, 3]);
    assert_eq!(runs[0].ignored, vec![false, true, false]);
    let c = super::Choices::of(&runs);
    assert_eq!(c.total(), 6);
    assert_eq!(c.usage()["add"].runs, 2);
    assert_eq!(c.share("add"), 1000);
    assert_eq!(c.unused(), ["reset"]);
    assert_eq!(c.ignored_rate(), Some(333));
    assert_eq!(c.options().unwrap().median, 3);
    assert_eq!(c.forced_rate(), Some(333));
    let text = c.to_string();
    assert!(text.contains("rejected 33.3%"), "{text}");
    assert!(text.contains("unused commands: reset"), "{text}");
    assert!(text.contains("only one 33.3%"), "{text}");
}

#[test]
fn 選択の幅は記録を指定しなければ使用回数だけを出す() {
    let runs = Fuzz::<staged::Rules>::new()
        .seeds([1])
        .steps(4)
        .policy(Fixed::new([staged::Command::Set { n: 3 }]))
        .run();
    let c = super::Choices::of(&runs);
    assert!(runs[0].options.is_empty() && runs[0].ignored.is_empty());
    assert_eq!(c.ignored_rate(), None);
    assert_eq!(c.options(), None);
    // 仕込みは使われなかったコマンドに数えない。使われた add もないので add が出る
    assert_eq!(c.unused(), ["add"]);
}

#[test]
fn 状態の到達数は実行ごとの異なる状態と全体の累計を数える() {
    omochabox::Lang::En.set();
    // 状態は 0 → 1 → 1(add 0 は変えない)→ 2 で、1回の実行は3状態。同じ操作列の2回目は新しい状態がない
    let runs = Fuzz::<two::Rules>::new()
        .seeds([1, 2])
        .no_steps()
        .policy(Fixed::new([
            two::Command::Add { n: 1 },
            two::Command::Add { n: 0 },
            two::Command::Add { n: 1 },
        ]))
        .reach(|s: &Count| format!("{s:?}"))
        .run();
    assert_eq!(runs[0].reached.len(), 3);
    let r = super::Reach::of(&runs);
    assert_eq!(r.runs(), 2);
    assert_eq!(r.distinct(), 3);
    assert_eq!(r.growth(), [3, 3]);
    assert_eq!(r.per_run().unwrap().median, 3);
    assert_eq!(r.new_rate(1), 0);
    assert_eq!(r.new_rate(2), 500);
    assert_eq!(r.new_rate(10), 500);
    let text = r.to_string();
    assert!(text.contains("reached 3 states (2 runs)"), "{text}");
    assert!(
        text.contains("of the last 1 runs, 0.0% found new states"),
        "{text}"
    );
}

#[test]
fn 状態の到達数は表記が同じ状態を1つと数える() {
    // 偶奇だけを表記にすると、0・1・1・2 は「偶・奇・奇・偶」で2状態
    let runs = Fuzz::<two::Rules>::new()
        .seeds([1])
        .no_steps()
        .policy(Fixed::new([
            two::Command::Add { n: 1 },
            two::Command::Add { n: 0 },
            two::Command::Add { n: 1 },
        ]))
        .reach(|s: &Count| (s.0 % 2).to_string())
        .run();
    assert_eq!(super::Reach::of(&runs).distinct(), 2);
}

#[test]
fn 状態の到達数は記録を指定しなければ数えない() {
    let runs = Fuzz::<pure::Rules>::new().seeds([1]).steps(3).run();
    assert!(runs[0].reached.is_empty());
    let r = super::Reach::of(&runs);
    assert_eq!(r.distinct(), 0);
    assert_eq!(super::Reach::of::<pure::Rules>(&[]).new_rate(5), 0);
    assert_eq!(super::Reach::of::<pure::Rules>(&[]).per_run(), None);
}

#[test]
fn 並列に流しても_1つのスレッドで流したのと同じ列になる() {
    let make = |seeds: Vec<u64>| {
        Fuzz::<pure::Rules>::new()
            .seeds(seeds)
            .steps(30)
            .policy(|rng: &mut Rng, _: &Count| pure::Command::Add { n: rng.below(5) })
            .run()
    };
    let one = make((1..=13).collect());
    for threads in [0, 1, 3, 20] {
        let many = parallel(1..=13, threads, make);
        assert_eq!(many.len(), one.len());
        for (a, b) in one.iter().zip(&many) {
            assert_eq!(a.seed, b.seed);
            assert_eq!(a.state, b.state);
            assert_eq!(a.events, b.events);
        }
    }
}

#[test]
fn labeler_in_はイベントと直後の状態からラベルを作り_実行ごとに残す() {
    // 足したあとの合計が偶数か奇数かでラベルを分ける(イベントだけでは決まらない)
    let parity = |e: &u64, s: &Count| {
        Some(format!(
            "add{e}@{}",
            if s.0 % 2 == 0 { "even" } else { "odd" }
        ))
    };
    let runs = Fuzz::<two::Rules>::new()
        .seeds([1])
        .policy(Fixed::new([
            two::Command::Add { n: 1 },
            two::Command::Add { n: 1 },
        ]))
        .labeler_in(parity)
        .run();
    // 決定論の確認で2回流しても、ラベルは実行ごとに残るので2倍にならない
    assert_eq!(runs[0].labels, ["add1@odd", "add1@even"]);
    let mut cover = Coverage::<two::Rules>::new().labeler_in(parity);
    cover.add_runs(&runs);
    assert_eq!(cover.label_count("add1@odd"), 1);
    cover.run_scenario("add 2\n").unwrap();
    assert_eq!(cover.label_count("add2@even"), 1);
}

#[test]
fn tally_histogram_は値ごとの回数を数える() {
    let mut tally = super::Tally::new();
    for v in [2, 1, 2] {
        tally.value("n", v);
    }
    assert_eq!(tally.values("n"), &[2, 1, 2]);
    assert_eq!(
        tally.histogram("n").into_iter().collect::<Vec<_>>(),
        [(1, 1), (2, 2)]
    );
    assert!(tally.values("none").is_empty());
}

#[test]
fn driver_step_until_は条件まで進めて進めた数を返す() {
    let mut d = super::Driver::<pure::Rules>::new(Count(1));
    assert_eq!(d.step_until(|s| s.0 >= 8, 10), 3);
    assert_eq!(d.state(), &Count(8));
    assert_eq!(d.step_until(|s| s.0 >= 8, 10), 0);
}

#[test]
#[should_panic(expected = "the condition is still false after 2 steps")]
fn driver_step_until_は上限を超えたら止まる() {
    omochabox::Lang::En.set();
    super::Driver::<pure::Rules>::new(Count(1)).step_until(|s| s.0 > 100, 2);
}

#[test]
fn driver_script_は_at_つきの台本を流し_不変条件を確かめる() {
    let mut d = super::Driver::<pure::Rules>::new(Count(0)).check(|_, _, after, _| {
        if after.0 < 10_000 {
            Ok(())
        } else {
            Err("大きすぎる".into())
        }
    });
    let events = d
        .script("add 1\n@2 add 3\nrepeat 2 add 1\nshow\n@+1\n")
        .to_vec();
    assert_eq!(events, [1, 3, 1, 1]);
    // add 1 → 2 ステップ(1 → 2 → 4)→ add 3(7)→ add 1 ×2(9)→ 1 ステップ(18)
    assert_eq!(d.state(), &Count(18));
    assert_eq!(d.steps_taken(), 3);
}

#[test]
#[should_panic(expected = "cannot read the script")]
fn driver_script_は読めない台本で止まる() {
    omochabox::Lang::En.set();
    super::Driver::<pure::Rules>::new(Count(0)).script("fly 1\n");
}

#[test]
fn assert_snapshots_は台本のないディレクトリでは何もせずに通す() {
    let dir = std::env::temp_dir().join(format!("omochabox-empty-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    super::assert_snapshots(&dir, |_, _| unreachable!("台本がないので呼ばれない"));
    std::fs::remove_dir(&dir).unwrap();
}

#[test]
#[should_panic(expected = "does not exist (check the path of the script directory)")]
fn assert_snapshots_はディレクトリがなければ失敗する() {
    omochabox::Lang::En.set();
    super::assert_snapshots("/nonexistent/omochabox/scenarios", |_, _| String::new());
}
