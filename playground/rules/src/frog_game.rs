//! かえるの川わたり(`examples/tutorial/01-frog`)と yomi の対応。元のソースは `omochabox-yomi/tests/frog/frog.yomi`。

use omochabox_yomi::from_script_rng;
use omochabox_yomi::yomi_core::{
    FromValue, IntoValue, Package, PackageReg, Registry, RegistryError, Value, YomiType,
};
use omochabox_yomi::yomi_std::rand::Rng as ScriptRng;
use tutorial_frog::frog::data::{LaneKind, GOAL_Y, H, LANES, NESTS, W};
use tutorial_frog::frog::rules::{Command, Rules};
use tutorial_frog::frog::{self, Crossing};

use crate::io::tr;
use crate::script::{compile, number, Game};

/// かえるの川わたりのルールを yomi で動かす。
pub struct FrogGame;

/// 受け渡す型。見本の型には `YomiType` を付けられない(別のクレートの型)ので、写しを作って変換する。
mod host {
    use super::*;

    macro_rules! mirror {
        ($name:ident { $($v:ident),* }) => {
            #[derive(Clone, Copy, YomiType)]
            #[yomi(namespace = "game")]
            pub enum $name { $($v),* }
            impl From<$name> for frog::$name {
                fn from(v: $name) -> Self {
                    match v { $($name::$v => frog::$name::$v),* }
                }
            }
        };
    }
    mirror!(End { Clear, GameOver });
    #[rustfmt::skip]
    mirror!(Cause { Car, Water, Carried, Bank, Filled, TimeUp });
    #[rustfmt::skip]
    mirror!(Ignore { NotStarted, AlreadyStarted, Finished, Edge });

    #[derive(Clone, Copy, YomiType)]
    #[yomi(namespace = "game")]
    pub enum Dir {
        Up,
        Down,
        Left,
        Right,
    }

    #[derive(Clone, Copy, YomiType)]
    #[yomi(namespace = "game")]
    pub struct Pos {
        pub x: i64,
        pub y: i64,
    }

    #[derive(YomiType)]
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

    // スクリプトの中で宣言した状態(型の名前は `モジュール::型`)
    #[derive(YomiType)]
    #[yomi(namespace = "frog")]
    pub enum Phase {
        Ready,
        Playing,
        Finished(End),
    }

    #[derive(YomiType)]
    #[yomi(namespace = "frog")]
    pub struct Fly {
        pub nest: i64,
        pub left: i64,
    }

    #[derive(YomiType)]
    #[yomi(namespace = "frog", name = "Crossing")]
    pub struct State {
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

struct Types;

impl Package for Types {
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

/// `0..size` の整数に直す(画面と文言が添字・位置に使うので、外れた値は通さない)。
fn within(what: &str, value: i64, size: usize) -> Result<u8, String> {
    match u8::try_from(value) {
        Ok(v) if usize::from(v) < size => Ok(v),
        _ => Err(tr!(
            "{what} が {value} になりました(0〜{} にしてください)",
            "{what} became {value} (it must be 0 to {})",
            size - 1
        )),
    }
}

fn pos(p: host::Pos) -> Result<frog::Pos, String> {
    Ok(frog::Pos {
        x: within(&tr!("かえるの x", "x of the frog"), p.x, W.into())?,
        y: within(&tr!("かえるの y", "y of the frog"), p.y, H.into())?,
    })
}

fn nest(n: i64) -> Result<u8, String> {
    within(&tr!("巣の番号", "the nest number"), n, NESTS.len())
}

/// 絵に使う定数を読む `fn`。ルールの後ろに足してコンパイルし、見本の定数と比べる(定数は非公開なので、別のモジュールからは読めない)。
const PROBE: &str = "
fn probe_board() -> list<int> { return [W, H, GOAL_Y] }
fn probe_nests() -> list<int> { return NESTS }
fn probe_lanes() -> list<(int, bool, str)> {
    let mut out: list<(int, bool, str)> = []
    for l in LANES { out.push((l.y, l.river, l.pattern)) }
    return out
}
";

impl Game for FrogGame {
    type Rules = Rules;
    const MODULE: &'static str = "frog";
    const STEPS: &'static [&'static str] = &["count", "flow", "clock", "dragonfly"];

    fn register(registry: &mut Registry) -> Result<(), RegistryError> {
        registry.package::<Types>().map(|_| ())
    }

    fn command(command: &Command) -> (&'static str, Vec<Value>) {
        match *command {
            Command::Start { seed } => ("start", vec![seed.cast_signed().into_value()]),
            Command::Hop { dir } => {
                let dir = match dir {
                    frog::Dir::Up => host::Dir::Up,
                    frog::Dir::Down => host::Dir::Down,
                    frog::Dir::Left => host::Dir::Left,
                    frog::Dir::Right => host::Dir::Right,
                };
                ("hop", vec![dir.into_value()])
            }
        }
    }

    fn running(state: &Crossing) -> bool {
        state.phase == frog::Phase::Playing
    }

    fn state(value: &Value) -> Result<Crossing, String> {
        let s = host::State::from_value(value).ok_or_else(|| tr!(
            "状態の形が違います。struct Crossing に元からあるフィールドの名前と型は変えないでください(足すのは自由です)",
            "the state has the wrong shape; do not change the names or types of the original fields of struct Crossing (you may add fields)",
        ))?;
        let offsets = s
            .offsets
            .iter()
            .map(|&o| within(&tr!("offsets の値", "a value of offsets"), o, W.into()))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Crossing {
            phase: match s.phase {
                host::Phase::Ready => frog::Phase::Ready,
                host::Phase::Playing => frog::Phase::Playing,
                host::Phase::Finished(end) => frog::Phase::Finished(end.into()),
            },
            tick: number("tick", s.tick)?,
            offsets: offsets.try_into().map_err(|_| {
                tr!(
                    "offsets は {} 個にしてください",
                    "offsets must have {} items",
                    LANES.len()
                )
            })?,
            frog: pos(s.frog)?,
            best_y: number("best_y", s.best_y)?,
            lives: number("lives", s.lives)?,
            time_left: number("time_left", s.time_left)?,
            nests: s.nests.try_into().map_err(|_| {
                tr!(
                    "nests は {} 個にしてください",
                    "nests must have {} items",
                    NESTS.len()
                )
            })?,
            dragonfly: match s.dragonfly {
                Some(f) => Some(frog::Fly {
                    nest: nest(f.nest)?,
                    left: number(&tr!("dragonfly の left", "left of the dragonfly"), f.left)?,
                }),
                None => None,
            },
            score: number("score", s.score)?,
            last_cause: s.last_cause.map(Into::into),
            rng: from_script_rng(s.rng),
        })
    }

    fn event(value: &Value) -> Result<frog::Event, String> {
        use host::Event as E;
        let event = E::from_value(value).ok_or_else(|| {
            tr!(
                "イベントは game::Event で返してください",
                "return events as game::Event"
            )
        })?;
        Ok(match event {
            E::Started(seed) => frog::Event::Started {
                seed: seed.cast_unsigned(),
            },
            E::Hopped(to) => frog::Event::Hopped { to: pos(to)? },
            E::Carried(to) => frog::Event::Carried { to: pos(to)? },
            E::Died(cause, at) => frog::Event::Died {
                cause: cause.into(),
                at: pos(at)?,
            },
            E::Respawned(lives) => frog::Event::Respawned {
                lives: number(&tr!("Respawned の残機", "the lives of Respawned"), lives)?,
            },
            E::NestFilled(n, bonus) => frog::Event::NestFilled {
                nest: nest(n)?,
                bonus: number(&tr!("NestFilled の点", "the bonus of NestFilled"), bonus)?,
            },
            E::DragonflyAppeared(n) => frog::Event::DragonflyAppeared { nest: nest(n)? },
            E::DragonflyLeft(n) => frog::Event::DragonflyLeft { nest: nest(n)? },
            E::Finished(end) => frog::Event::Finished { result: end.into() },
            E::Ignored(reason) => frog::Event::Ignored {
                reason: reason.into(),
            },
        })
    }

    /// 盤の絵(画面とログ)は見本の定数から描くので、ルールの側だけ変えると絵と食い違う。
    fn note(rules: &str) -> Option<String> {
        // 定数の名前や型を変えた書き換えでは比べられない
        let script = compile::<Self>(&format!("{rules}{PROBE}")).ok()?;
        let read = |name: &str| script.call(&format!("frog::probe_{name}"), Vec::new()).ok();
        let ints = |name| Vec::<i64>::from_value(&read(name)?);
        let lanes = Vec::<(i64, bool, String)>::from_value(&read("lanes")?)?;
        let same = ints("board")? == [W, H, GOAL_Y].map(i64::from)
            && ints("nests")? == NESTS.map(i64::from)
            && lanes.len() == LANES.len()
            && lanes.iter().zip(&LANES).all(|((y, river, pattern), l)| {
                *y == i64::from(l.y)
                    && *river == (l.kind == LaneKind::River)
                    && pattern == l.pattern
            });
        (!same).then(|| {
            tr!(
                "盤の大きさ・巣の位置・列の y と river と pattern は、ルールには効きますが、画面とログの盤の絵は元のままです",
                "the size of the board, the nests, and y, river and pattern of the lanes change the rules, but the board drawn on the screen and in the log stays the original one"
            )
        })
    }
}
