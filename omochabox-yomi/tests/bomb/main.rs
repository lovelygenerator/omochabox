//! examples/tips/minimal の爆弾を yomi で書き、Rust 版と同じ台本から同じログが出るかを確かめる
//! (スクリプトで試し、固まったら Rust に移す使い方の確認)。乱数が omochabox::Rng と同じ列になることも確かめる。

use std::sync::OnceLock;

use omochabox::RuleSet;
use omochabox_runtime::{report::run, testing::Fuzz, Format, Narrate, ValueRuntime};
use omochabox_yomi::yomi_core::{
    FromValue, IntoValue, Package, PackageReg, Registry, Source, Value, YomiType,
};
use omochabox_yomi::yomi_std::rand::Rng as ScriptRng;
use omochabox_yomi::{from_script_rng, to_script_rng, Script, ScriptRules, State};

/// スクリプトが返すイベント(ホストの型)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, YomiType)]
#[yomi(namespace = "game")]
pub enum Event {
    Lit(i64),
    Burning(i64),
    Exploded,
    Ignored,
    Rolled(i64),
    Flipped(bool),
}

struct Game;

impl Package for Game {
    const NAME: &'static str = "game";
    type State = ();
    type Persistent = ();
    type Cues = ();

    fn register(reg: &mut PackageReg<'_, Self>) {
        reg.ty::<Event>();
    }
}

fn load(name: &str, text: &str) -> Script {
    let mut reg = Registry::new();
    reg.package::<Game>().unwrap();
    Script::new(&[Source::core(name, text)], reg).unwrap_or_else(|e| panic!("{e}"))
}

pub struct BombScript;

impl ScriptRules for BombScript {
    fn script() -> &'static Script {
        static SCRIPT: OnceLock<Script> = OnceLock::new();
        SCRIPT.get_or_init(|| load("bomb", include_str!("bomb.yomi")))
    }
    const INIT: &'static str = "bomb::init";
}

pub struct DiceScript;

impl ScriptRules for DiceScript {
    fn script() -> &'static Script {
        static SCRIPT: OnceLock<Script> = OnceLock::new();
        SCRIPT.get_or_init(|| load("dice", include_str!("dice.yomi")))
    }
    const INIT: &'static str = "dice::init";
}

pub type Outcome = omochabox::Outcome<State<BombScript>, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 導火線に火をつける。
    #[rule(command)]
    pub fn light(state: State<BombScript>, fuse: u32) -> Outcome {
        BombScript::script().apply("bomb::light", state, vec![i64::from(fuse).into_value()])
    }

    /// 毎ステップ、導火線が1つ燃える。
    #[rule(on_step, order = 1)]
    pub fn burn(state: State<BombScript>) -> Outcome {
        BombScript::script().apply("bomb::burn", state, vec![])
    }
}

#[omochabox::rules]
pub mod dice {
    use super::*;

    pub type Outcome = omochabox::Outcome<State<DiceScript>, Event>;

    /// 振る。
    #[rule(command)]
    pub fn roll(state: State<DiceScript>, sides: u32) -> Outcome {
        DiceScript::script().apply("dice::roll", state, vec![i64::from(sides).into_value()])
    }

    /// 確率 num/den で表。
    #[rule(command)]
    pub fn coin(state: State<DiceScript>, num: u32, den: u32) -> Outcome {
        DiceScript::script().apply(
            "dice::coin",
            state,
            vec![i64::from(num).into_value(), i64::from(den).into_value()],
        )
    }

    /// 重ならない別の列へ進める。
    #[rule(command)]
    pub fn leap(state: State<DiceScript>) -> Outcome {
        DiceScript::script().apply("dice::leap", state, Vec::new())
    }
}

/// Rust 版(tip-minimal)の表示。examples/tips/minimal/src/main.rs と同じ文言。
struct RustText;

impl Narrate for RustText {
    type Rules = bomb::rules::Rules;
    const STEP: &'static str = "t";

    fn event(event: &bomb::Event) -> String {
        match event {
            bomb::Event::Lit { fuse } => format!("火がついた(あと{fuse})"),
            bomb::Event::Burning { left } => format!("じりじり…あと{left}"),
            bomb::Event::Exploded => "ドカン!".to_string(),
            bomb::Event::Ignored => "何も起きない".to_string(),
        }
    }

    fn state(state: &bomb::Bomb) -> Vec<String> {
        vec![format!("fuse={:?} exploded={}", state.fuse, state.exploded)]
    }
}

/// yomi 版の表示。イベントは Rust の型なので、文言は Rust 版と同じ書き方になる。
struct ScriptText;

impl Narrate for ScriptText {
    type Rules = rules::Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Lit(fuse) => format!("火がついた(あと{fuse})"),
            Event::Burning(left) => format!("じりじり…あと{left}"),
            Event::Exploded => "ドカン!".to_string(),
            Event::Ignored => "何も起きない".to_string(),
            Event::Rolled(v) => format!("{v} が出た"),
            Event::Flipped(hit) => format!("表: {hit}"),
        }
    }

    fn state(state: &State<BombScript>) -> Vec<String> {
        let fuse = match state.field("fuse") {
            Some(Value::Option(o)) if o.is_some() => match *o.get().unwrap() {
                Value::Int(n) => format!("Some({n})"),
                _ => unreachable!(),
            },
            _ => "None".to_string(),
        };
        let exploded = matches!(state.field("exploded"), Some(Value::Bool(true)));
        vec![format!("fuse={fuse} exploded={exploded}")]
    }
}

const SCENARIO: &str = include_str!("../../../examples/tips/minimal/scenarios/bomb.scn");

#[test]
fn yomi_で書いた爆弾は_rust_版と同じ台本から同じログを出す() {
    let rust = run::<RustText, _>(
        SCENARIO,
        ValueRuntime::<bomb::rules::Rules>::default(),
        Format::Text,
    )
    .unwrap();
    let script = run::<ScriptText, _>(
        SCENARIO,
        ValueRuntime::<rules::Rules>::default(),
        Format::Text,
    )
    .unwrap();
    assert!(rust.contains("ドカン!"), "{rust}");
    assert_eq!(script, rust);
}

#[test]
fn yomi_で書いた爆弾も_fuzz_で不変条件を確かめられる() {
    Fuzz::<rules::Rules>::new()
        .seeds(1..=50)
        .steps(30)
        .command(|rng, _| rules::Command::Light {
            fuse: rng.below(4) as u32,
        })
        .check(|before, after, events| {
            let exploded =
                |s: &State<BombScript>| matches!(s.field("exploded"), Some(Value::Bool(true)));
            if exploded(before) && after != before {
                return Err("爆発した後に状態が変わった".into());
            }
            if events.contains(&Event::Exploded) != (!exploded(before) && exploded(after)) {
                return Err("Exploded と「爆発した」が一致しない".into());
            }
            Ok(())
        })
        .run();
}

#[test]
fn yomi_の乱数は_omochabox_rng_と同じ列を出す() {
    let mut rng = omochabox::Rng::new(1);
    let mut state = State::<DiceScript>::default();
    for i in 0..300u32 {
        let (command, expected) = match i % 7 {
            0..=3 => {
                let sides = 2 + i % 9;
                let v = rng.below(u64::from(sides)) as i64 + 1;
                (dice::Command::Roll { sides }, vec![Event::Rolled(v)])
            }
            4 | 5 => {
                let (num, den) = (i % 5, 4 + i % 3);
                let hit = rng.chance(u64::from(num), u64::from(den));
                (dice::Command::Coin { num, den }, vec![Event::Flipped(hit)])
            }
            _ => {
                rng.jump();
                (dice::Command::Leap, Vec::new())
            }
        };
        let out = dice::Rules::handle(state, command);
        assert_eq!(out.events, expected, "{i} 手目");
        state = out.state;
    }
    let held = state
        .field("rng")
        .and_then(ScriptRng::from_value)
        .expect("rng がない");
    assert_eq!(from_script_rng(held), rng);
    assert_eq!(to_script_rng(&rng), held);
}

/// yomi の組み込みの乱数(`random`・`shuffle`・`choose`)を、シードを決めた VM で呼ぶ。
fn builtin(seed: u64, name: &str, args: Vec<Value>) -> Value {
    use omochabox_yomi::yomi_core::{compile, CompileOptions, Vm, VmConfig};
    use std::sync::Arc;
    const SRC: &str = "fn rolls(n: int, lo: int, hi: int) -> list<int> {\n  let mut out: list<int> = []\n  let mut i = 0\n  while i < n {\n    out.push(random(lo, hi))\n    i += 1\n  }\n  return out\n}\nfn deck(n: int) -> list<int> {\n  let mut xs = (0..n).collect()\n  xs.shuffle()\n  return xs\n}\nfn picks(n: int) -> list<int> {\n  let xs = [10, 20, 30, 40, 50, 60, 70]\n  let mut out: list<int> = []\n  let mut i = 0\n  while i < n {\n    out.push(xs.choose().unwrap_or(0))\n    i += 1\n  }\n  return out\n}\n";
    let registry = Registry::new();
    let (program, _) = compile(
        &[Source::core("same", SRC)],
        &registry,
        &CompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let program = Arc::new(program);
    let mut vm = Vm::new_shared(
        program.clone(),
        Arc::new(registry),
        VmConfig::default().seed(seed).start(""),
    )
    .unwrap();
    let entry = program.fn_entry(name).unwrap();
    vm.call_fn_entry(&entry, args).unwrap()
}

fn ints(v: Value) -> Vec<i64> {
    match v {
        Value::List(xs) => xs
            .iter()
            .map(|x| match x {
                Value::Int(i) => i,
                other => panic!("{other:?}"),
            })
            .collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn omochabox_rng_は_yomi_の組み込みの乱数と同じ値を出す() {
    for seed in [0, 1, 42, u64::MAX] {
        for (lo, hi) in [(1, 6), (-3, 3), (0, 999_999), (i64::MIN, i64::MAX)] {
            let mut rng = omochabox::Rng::new(seed);
            let expected: Vec<i64> = (0..50).map(|_| rng.range(lo, hi)).collect();
            let got = ints(builtin(
                seed,
                "same::rolls",
                vec![50.into_value(), lo.into_value(), hi.into_value()],
            ));
            assert_eq!(got, expected, "seed {seed} random({lo}, {hi})");
        }
        let mut rng = omochabox::Rng::new(seed);
        let mut deck: Vec<i64> = (0..20).collect();
        rng.shuffle(&mut deck);
        assert_eq!(
            ints(builtin(seed, "same::deck", vec![20.into_value()])),
            deck
        );

        let mut rng = omochabox::Rng::new(seed);
        let items = [10, 20, 30, 40, 50, 60, 70];
        let expected: Vec<i64> = (0..30).map(|_| rng.pick(&items)).collect();
        assert_eq!(
            ints(builtin(seed, "same::picks", vec![30.into_value()])),
            expected
        );
    }
}
