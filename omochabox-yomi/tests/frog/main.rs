//! チュートリアル第1回(かえるの川わたり)のルールを yomi で書き、Rust 版と1操作ごとに比べる。
//!
//! 台本9本のログの一致に加えて、ランダムな操作と前を見る遊び手の操作列で、状態(乱数を含む)とイベントを毎回比べる。
//! 速さの計測は `cargo test --release --test frog -- --ignored --nocapture --test-threads 1`。

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use omochabox::{RuleSet, Status};
use omochabox_runtime::testing::{Fixed, Fuzz, Policy, Rng};
use omochabox_runtime::{report::run, Format, Narrate, ValueRuntime};
use omochabox_yomi::yomi_core::{IntoValue, Package, PackageReg, Registry, Source, YomiType};
use omochabox_yomi::yomi_std::rand::Rng as ScriptRng;
use omochabox_yomi::{from_script_rng, Script, ScriptRules, State};
use tutorial_frog::frog::{self, Crossing};
use tutorial_frog::narration::FrogText;

#[path = "../../../examples/tutorial/01-frog/tests/common/mod.rs"]
mod common;

/// スクリプトと受け渡す型。Rust 版の型には `YomiType` を付けられない(別のクレートの型)ので、写しを作って変換する。
mod host {
    use super::*;

    macro_rules! mirror {
        ($name:ident { $($v:ident),* }) => {
            #[derive(Debug, Clone, Copy, PartialEq, Eq, YomiType)]
            #[yomi(namespace = "game")]
            pub enum $name { $($v),* }
            impl From<$name> for frog::$name {
                fn from(v: $name) -> Self {
                    match v { $($name::$v => frog::$name::$v),* }
                }
            }
            impl From<frog::$name> for $name {
                fn from(v: frog::$name) -> Self {
                    match v { $(frog::$name::$v => $name::$v),* }
                }
            }
        };
    }
    mirror!(Dir {
        Up,
        Down,
        Left,
        Right
    });
    mirror!(End { Clear, GameOver });
    mirror!(Cause {
        Car,
        Water,
        Carried,
        Bank,
        Filled,
        TimeUp
    });
    mirror!(Ignore {
        NotStarted,
        AlreadyStarted,
        Finished,
        Edge
    });

    #[derive(Debug, Clone, Copy, PartialEq, Eq, YomiType)]
    #[yomi(namespace = "game")]
    pub struct Pos {
        pub x: i64,
        pub y: i64,
    }

    impl From<Pos> for frog::Pos {
        fn from(p: Pos) -> Self {
            frog::Pos {
                x: p.x.try_into().unwrap(),
                y: p.y.try_into().unwrap(),
            }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, YomiType)]
    #[yomi(namespace = "game")]
    pub enum Event {
        Started(i64),
        Hopped(Pos),
        Carried(Pos),
        Died(Cause, Pos),
        Respawned(i64),
        NestFilled(i64, i64),
        DragonflyAppeared(i64),
        DragonflyLeft(i64),
        Finished(End),
        Ignored(Ignore),
    }

    impl From<Event> for frog::Event {
        fn from(e: Event) -> Self {
            let n = |v: i64| u8::try_from(v).unwrap();
            match e {
                Event::Started(seed) => frog::Event::Started {
                    seed: seed.cast_unsigned(),
                },
                Event::Hopped(to) => frog::Event::Hopped { to: to.into() },
                Event::Carried(to) => frog::Event::Carried { to: to.into() },
                Event::Died(cause, at) => frog::Event::Died {
                    cause: cause.into(),
                    at: at.into(),
                },
                Event::Respawned(lives) => frog::Event::Respawned { lives: n(lives) },
                Event::NestFilled(nest, bonus) => frog::Event::NestFilled {
                    nest: n(nest),
                    bonus: bonus.try_into().unwrap(),
                },
                Event::DragonflyAppeared(nest) => frog::Event::DragonflyAppeared { nest: n(nest) },
                Event::DragonflyLeft(nest) => frog::Event::DragonflyLeft { nest: n(nest) },
                Event::Finished(end) => frog::Event::Finished { result: end.into() },
                Event::Ignored(reason) => frog::Event::Ignored {
                    reason: reason.into(),
                },
            }
        }
    }

    // スクリプトの中で宣言した状態の読み取り用の写し(型の名前は `モジュール::型`)
    #[derive(Debug, YomiType)]
    #[yomi(namespace = "frog")]
    pub enum Phase {
        Ready,
        Playing,
        Finished(End),
    }

    #[derive(Debug, YomiType)]
    #[yomi(namespace = "frog")]
    pub struct Fly {
        pub nest: i64,
        pub left: i64,
    }

    #[derive(Debug, YomiType)]
    #[yomi(namespace = "frog", name = "Crossing")]
    pub struct Mirror {
        pub phase: Phase,
        pub tick: i64,
        pub offsets: Vec<i64>,
        pub frog: Pos,
        pub best_y: i64,
        pub lives: i64,
        pub time_left: i64,
        pub nests: Vec<bool>,
        pub dragonfly: Option<Fly>,
        pub score: i64,
        pub last_cause: Option<Cause>,
        pub rng: ScriptRng,
    }
}

struct Game;

impl Package for Game {
    const NAME: &'static str = "game";
    type State = ();
    type Persistent = ();
    type Cues = ();

    fn register(reg: &mut PackageReg<'_, Self>) {
        reg.ty::<host::Dir>();
        reg.ty::<host::End>();
        reg.ty::<host::Cause>();
        reg.ty::<host::Ignore>();
        reg.ty::<host::Pos>();
        reg.ty::<host::Event>();
    }
}

pub struct FrogScript;

impl ScriptRules for FrogScript {
    fn script() -> &'static Script {
        static SCRIPT: OnceLock<Script> = OnceLock::new();
        SCRIPT.get_or_init(|| {
            let mut reg = Registry::new();
            reg.package::<Game>().unwrap();
            Script::new(&[Source::core("frog", include_str!("frog.yomi"))], reg)
                .unwrap_or_else(|e| panic!("{e}"))
        })
    }
    const INIT: &'static str = "frog::init";
}

type Frog = State<FrogScript>;

/// yomi の状態を Rust 版の状態に変える(比較・表示用)。
fn to_rust(s: &Frog) -> Crossing {
    let m: host::Mirror = s.read().expect("状態の形が違う");
    let n = |v: i64| u8::try_from(v).unwrap();
    Crossing {
        phase: match m.phase {
            host::Phase::Ready => frog::Phase::Ready,
            host::Phase::Playing => frog::Phase::Playing,
            host::Phase::Finished(end) => frog::Phase::Finished(end.into()),
        },
        tick: m.tick.try_into().unwrap(),
        offsets: m
            .offsets
            .into_iter()
            .map(n)
            .collect::<Vec<_>>()
            .try_into()
            .unwrap(),
        frog: m.frog.into(),
        best_y: n(m.best_y),
        lives: n(m.lives),
        time_left: m.time_left.try_into().unwrap(),
        nests: m.nests.try_into().unwrap(),
        dragonfly: m.dragonfly.map(|f| frog::Fly {
            nest: n(f.nest),
            left: f.left.try_into().unwrap(),
        }),
        score: m.score.try_into().unwrap(),
        last_cause: m.last_cause.map(Into::into),
        rng: from_script_rng(m.rng),
    }
}

pub type Outcome = omochabox::Outcome<Frog, frog::Event>;

fn apply(name: &str, state: Frog, args: Vec<omochabox_yomi::yomi_core::Value>) -> Outcome {
    FrogScript::script()
        .apply::<FrogScript, host::Event>(name, state, args)
        .map_events(Into::into)
}

#[omochabox::rules]
pub mod rules {
    use super::*;
    use tutorial_frog::frog::Dir;

    #[rule(command)]
    pub fn start(state: Frog, seed: u64) -> Outcome {
        apply("frog::start", state, vec![seed.cast_signed().into_value()])
    }

    #[rule(command)]
    pub fn hop(state: Frog, dir: Dir) -> Outcome {
        apply("frog::hop", state, vec![host::Dir::from(dir).into_value()])
    }

    #[rule(on_step, order = 0)]
    pub fn count(state: Frog) -> Outcome {
        apply("frog::count", state, vec![])
    }

    #[rule(on_step, order = 10)]
    pub fn flow(state: Frog) -> Outcome {
        apply("frog::flow", state, vec![])
    }

    #[rule(on_step, order = 40)]
    pub fn clock(state: Frog) -> Outcome {
        apply("frog::clock", state, vec![])
    }

    #[rule(on_step, order = 50)]
    pub fn dragonfly(state: Frog) -> Outcome {
        apply("frog::dragonfly", state, vec![])
    }

    #[rule(step_when)]
    pub fn step_when(state: &Frog) -> bool {
        let phase = state.field("phase").and_then(|v| {
            use omochabox_yomi::yomi_core::FromValue;
            host::Phase::from_value(v)
        });
        matches!(phase, Some(host::Phase::Playing))
    }

    /// 進行の状態は Rust 版のものを使う(比べるのはルールの中身)
    #[rule(status)]
    pub fn status(state: &Frog) -> Status {
        frog::rules::Rules::status(&to_rust(state))
    }
}

/// yomi 版の表示。文言は Rust 版のものをそのまま使う。
struct ScriptText;

impl Narrate for ScriptText {
    type Rules = rules::Rules;
    const STEP: &'static str = FrogText::STEP;

    fn event(event: &frog::Event) -> String {
        FrogText::event(event)
    }

    fn minor(event: &frog::Event, state: &Frog) -> bool {
        FrogText::minor(event, &to_rust(state))
    }

    fn state(state: &Frog) -> Vec<String> {
        FrogText::state(&to_rust(state))
    }
}

fn scenarios() -> Vec<(String, String)> {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../examples/tutorial/01-frog/scenarios"
    );
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "scn"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect();
    all.sort();
    all
}

#[test]
fn yomi_で書いたかえるは_rust_版とすべての台本で同じログを出す() {
    let all = scenarios();
    assert_eq!(all.len(), 9);
    for (name, source) in all {
        for format in [Format::Text, Format::JsonLines] {
            let rust = run::<FrogText, _>(
                &source,
                ValueRuntime::<frog::rules::Rules>::default(),
                format,
            )
            .unwrap();
            let script =
                run::<ScriptText, _>(&source, ValueRuntime::<rules::Rules>::default(), format)
                    .unwrap();
            assert!(rust.lines().count() > 3, "{name}: {rust}");
            assert_eq!(script, rust, "{name}");
        }
    }
}

fn translate(c: &frog::rules::Command) -> rules::Command {
    match *c {
        frog::rules::Command::Start { seed } => rules::Command::Start { seed },
        frog::rules::Command::Hop { dir } => rules::Command::Hop { dir },
    }
}

/// 遊び手は Rust 版の状態だけを見て選び、両方に同じ操作を当てる。比べた操作の数と、決着した回数を返す。
fn compare(seed: u64, steps: usize, mut policy: impl Policy<frog::rules::Rules>) -> (usize, bool) {
    let mut rng = Rng::new(seed);
    policy.reset();
    let mut rust = Crossing::default();
    let mut script = Frog::default();
    let mut n = 0;
    for step in 0..steps {
        if let Some(c) = policy.choose(&mut rng, &rust) {
            let a = frog::rules::Rules::handle(rust, c.clone());
            let b = rules::Rules::handle(script, translate(&c));
            assert_eq!(b.events, a.events, "シード {seed} {step} 手目 {c:?}");
            (rust, script) = (a.state, b.state);
            assert_eq!(to_rust(&script), rust, "シード {seed} {step} 手目 {c:?}");
            n += 1;
        }
        for (r, s) in frog::rules::Rules::ON_STEP
            .iter()
            .zip(rules::Rules::ON_STEP)
        {
            assert_eq!(r.name, s.name);
            let (a, b) = ((r.apply)(rust), (s.apply)(script));
            assert_eq!(b.events, a.events, "シード {seed} {step} {}", r.name);
            (rust, script) = (a.state, b.state);
            assert_eq!(to_rust(&script), rust, "シード {seed} {step} {}", r.name);
            n += 1;
        }
    }
    (n, matches!(rust.phase, frog::Phase::Finished(_)))
}

#[test]
fn 操作列を流しても_yomi_版と_rust_版の状態とイベントが一致する() {
    use frog::rules::Command;
    let (mut ops, mut finished) = (0, 0);
    for seed in 1..=30 {
        // i64 に収まらないシードも混ぜる
        let game = if seed % 2 == 0 { seed } else { u64::MAX - seed };
        let start = || Fixed::new([Command::Start { seed: game }]);
        for (n, end) in [
            compare(seed, 400, start().then(common::random)),
            compare(
                seed,
                1500,
                start().then(common::Cautious::new().slip(1, 30)),
            ),
        ] {
            ops += n;
            finished += usize::from(end);
        }
    }
    println!("比べた操作 {ops}、決着 {finished}/60");
    assert!(finished > 30, "{finished}");
}

#[test]
fn yomi_版も_fuzz_の決定論とコマンドの往復の検査を通る() {
    Fuzz::<rules::Rules>::new()
        .seeds(1..=10)
        .steps(300)
        .policy(
            Fixed::new([rules::Command::Start { seed: 7 }])
                .then(|rng: &mut Rng, s: &Frog| translate(&common::random(rng, &to_rust(s)))),
        )
        .check(|_, after, _| tutorial_frog::check::invariants(&to_rust(after)))
        .run();
}

/// 1ステップ(`on_step` 4本と `step_when` 4回)の平均の時間。5回測って最も速いもの。
fn per_step<R: RuleSet>(start: R::Command) -> Duration
where
    R::State: Default + Clone,
{
    const STEPS: u32 = 20_000;
    (0..5)
        .map(|_| {
            // 100 ステップごとに最初の局面からやり直し、決着して止まるのを避ける
            let first = R::handle(R::State::default(), start.clone()).state;
            let t = Instant::now();
            for _ in 0..STEPS / 100 {
                let mut s = first.clone();
                for _ in 0..100 {
                    s = R::step(s).state;
                }
                std::hint::black_box(&s);
            }
            t.elapsed() / STEPS
        })
        .min()
        .unwrap()
}

#[test]
#[ignore = "計測(--release で走らせる)"]
fn 計測_1ステップの時間() {
    let rust = per_step::<frog::rules::Rules>(frog::rules::Command::Start { seed: 7 });
    let script = per_step::<rules::Rules>(rules::Command::Start { seed: 7 });
    println!(
        "Rust {rust:?} / yomi {script:?}({:.0} 倍)",
        script.as_nanos() as f64 / rust.as_nanos().max(1) as f64
    );
}

#[test]
#[ignore = "計測(--release で走らせる)"]
fn 計測_並列に流したときの時間() {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    for n in [1, 2, threads] {
        let t = Instant::now();
        let runs = omochabox_runtime::testing::parallel(1..=40, n, |seeds| {
            Fuzz::<rules::Rules>::new()
                .seeds(seeds)
                .steps(2_000)
                .uncovered(["start", "hop"])
                .policy(Fixed::new([rules::Command::Start { seed: 7 }]))
                .run()
        });
        println!("{n} スレッド: {:?}({} 本)", t.elapsed(), runs.len());
    }
}
