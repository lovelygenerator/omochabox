//! 爆弾(`examples/tips/minimal`)と yomi の対応。元のソースは `omochabox-yomi/tests/bomb/bomb.yomi`。

use bomb::rules::{Command, Rules};
use bomb::Bomb;
use omochabox_yomi::yomi_core::{
    FromValue, IntoValue, Package, PackageReg, Registry, RegistryError, Value, YomiType,
};

use crate::script::{number, Game};

/// 爆弾のルールを yomi で動かす。
pub struct BombGame;

/// スクリプトが返すイベント。
#[derive(YomiType)]
#[yomi(namespace = "game")]
enum Event {
    Lit(i64),
    Burning(i64),
    Exploded,
    Ignored,
}

/// スクリプトの中で宣言した状態。
#[derive(YomiType)]
#[yomi(namespace = "bomb", name = "Bomb")]
struct State {
    fuse: Option<i64>,
    exploded: bool,
}

struct Types;

impl Package for Types {
    const NAME: &'static str = "game";
    type State = ();
    type Persistent = ();
    type Cues = ();

    fn register(reg: &mut PackageReg<'_, Self>) {
        reg.ty::<Event>();
    }
}

impl Game for BombGame {
    type Rules = Rules;
    const MODULE: &'static str = "bomb";
    const STEPS: &'static [&'static str] = &["burn"];

    fn register(registry: &mut Registry) -> Result<(), RegistryError> {
        registry.package::<Types>().map(|_| ())
    }

    fn command(command: &Command) -> (&'static str, Vec<Value>) {
        match *command {
            Command::Light { fuse } => ("light", vec![i64::from(fuse).into_value()]),
        }
    }

    fn running(_: &Bomb) -> bool {
        true
    }

    fn state(value: &Value) -> Result<Bomb, String> {
        let s = State::from_value(value).ok_or(
            "状態の形が違います。struct Bomb の fuse: Option<int> と exploded: bool は残してください",
        )?;
        Ok(Bomb {
            fuse: s.fuse.map(|n| number("fuse", n)).transpose()?,
            exploded: s.exploded,
        })
    }

    fn event(value: &Value) -> Result<bomb::Event, String> {
        let event = Event::from_value(value).ok_or("イベントは game::Event で返してください")?;
        Ok(match event {
            Event::Lit(fuse) => bomb::Event::Lit {
                fuse: number("Lit の値", fuse)?,
            },
            Event::Burning(left) => bomb::Event::Burning {
                left: number("Burning の値", left)?,
            },
            Event::Exploded => bomb::Event::Exploded,
            Event::Ignored => bomb::Event::Ignored,
        })
    }
}
