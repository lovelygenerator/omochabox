//! ブリッジのうち、Godot を使わない部分([`Host`])の検査。Godot の中での検査は `examples/frog/tests`。

use omochabox_godot::Host;
use omochabox_runtime::{Recorded, Runtime, ValueRuntime};
use tutorial_frog::frog::rules::{Command, Rules};
use tutorial_frog::frog::{Dir, Event, Pos};

#[test]
fn 溜めたコマンドは次の区切りで出した順に当たる() {
    let mut host = Host::<Rules>::default();
    host.submit("start 3").unwrap();
    host.submit("hop up").unwrap();
    assert_eq!(
        host.state(),
        &Default::default(),
        "区切りまで状態は変わらない"
    );
    let events = host.flush();
    assert_eq!(
        events,
        [
            Event::Started { seed: 3 },
            Event::Hopped {
                to: Pos { x: 6, y: 1 }
            }
        ]
    );
    assert_eq!(host.tick(), 0, "flush はステップを進めない");
    assert!(host.flush().is_empty(), "同じコマンドは2回当たらない");
}

#[test]
fn 読めない行はエラーになり何も当たらない() {
    let mut host = Host::<Rules>::default();
    assert!(host.submit("jump up").is_err());
    assert!(host.submit("hop sideways").is_err());
    assert!(host.flush().is_empty());
}

#[test]
fn 台本はランタイムに直接当てたときと同じ状態になる() {
    let source = include_str!("../../examples/tutorial/01-frog/scenarios/clear.scn");
    let mut host = Host::<Rules>::default();
    host.play(source).unwrap();
    while host.playing() {
        host.step();
    }

    let mut plain = ValueRuntime::<Rules>::default();
    for (tick, command) in omochabox_runtime::scenario::commands::<Rules>(source).unwrap() {
        while plain.tick() < tick {
            plain.step();
        }
        plain.command(command);
    }
    while plain.tick() < host.tick() {
        plain.step();
    }
    assert_eq!(host.state(), plain.state());
}

#[test]
fn 別のランタイムを包め_コマンドは型のままでも出せる() {
    let mut host = Host::<Rules, _>::with_runtime(Recorded::new(ValueRuntime::default()));
    host.submit("start 3").unwrap();
    host.step();
    host.push(Command::Hop { dir: Dir::Up });
    host.step();
    assert_eq!(
        host.runtime().log(),
        [
            (0, Command::Start { seed: 3 }),
            (1, Command::Hop { dir: Dir::Up })
        ]
    );
}
