//! Bevy ブリッジの検証: Bevy の中で動かした結果が、素の `ValueRuntime` と一致すること、
//! コマンドが `SubmitCommand` だけで入ること、`Project` で作った写しが状態と一致することを確かめる。
//! 後半は既定の `FixedUpdate` を Bevy の時間(`TimePlugin` と `Time<Fixed>`)で回し、
//! 画面の更新とティックの速さが違っても、コマンドが落ちず・重ならず、ティックの数が経過時間で決まることを確かめる。

use bevy_app::{App, Update};
use bevy_ecs::prelude::*;
use bevy_time::{Fixed, Time, TimePlugin, TimeUpdateStrategy};
use game_rts_skirmish::skirmish::rules::{Command, Rules};
use game_rts_skirmish::skirmish::{Battlefield, Event, Kind, Pos, Team, UnitId};
use omochabox_bevy::{OmochaboxDefault, Project, ProjectPlugin, RuleEvent, Sim, SubmitCommand};
use omochabox_runtime::{Runtime, ValueRuntime};
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Resource, Default)]
struct Log(Vec<Event>);

fn collect(mut events: MessageReader<RuleEvent<Rules>>, mut log: ResMut<Log>) {
    log.0.extend(events.read().map(|e| e.0));
}

/// 状態の写し: ユニットごとにエンティティを持ち、位置を更新し、倒れたら消す。
#[derive(Component, Debug, PartialEq)]
struct View {
    id: UnitId,
    pos: Pos,
}

#[derive(Default)]
struct Projection {
    entities: BTreeMap<UnitId, Entity>,
}

impl Project<Rules> for Projection {
    fn update(&mut self, commands: &mut Commands, state: &Battlefield, _events: &[&Event]) {
        let alive: Vec<UnitId> = state.units().iter().map(|u| u.id).collect();
        self.entities.retain(|id, entity| {
            let keep = alive.contains(id);
            if !keep {
                commands.entity(*entity).despawn();
            }
            keep
        });
        for unit in state.units() {
            let view = View {
                id: unit.id,
                pos: unit.pos,
            };
            match self.entities.get(&unit.id) {
                Some(entity) => {
                    commands.entity(*entity).insert(view);
                }
                None => {
                    let entity = commands.spawn(view).id();
                    self.entities.insert(unit.id, entity);
                }
            }
        }
    }
}

fn commands() -> Vec<Command> {
    vec![
        Command::Spawn {
            team: Team::Red,
            kind: Kind::Infantry,
            x: 400,
            y: 320,
        },
        Command::Spawn {
            team: Team::Blue,
            kind: Kind::Cavalry,
            x: 560,
            y: 320,
        },
        Command::Attack {
            team: Team::Red,
            unit: UnitId(1),
            x: 880,
            y: 320,
        },
        Command::Attack {
            team: Team::Blue,
            unit: UnitId(2),
            x: 80,
            y: 320,
        },
    ]
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(OmochaboxDefault::<Rules>::default().in_schedule(Update))
        .add_plugins(ProjectPlugin::<Rules, _>::new(Projection::default()).in_schedule(Update))
        .init_resource::<Log>()
        .add_systems(Update, collect);
    app
}

#[test]
fn bevy_の中で動かしても素のランタイムと同じ状態になる() {
    let mut app = app();
    let mut plain = ValueRuntime::<Rules>::default();
    for command in commands() {
        app.world_mut()
            .write_message(SubmitCommand::<Rules>::new(command.clone()));
        plain.command(command);
        app.update();
        plain.step();
    }
    for _ in 0..80 {
        app.update();
        plain.step();
    }
    let sim = app.world().resource::<Sim<Rules>>();
    assert_eq!(sim.state(), plain.state());
    assert_eq!(sim.tick(), plain.tick());
}

#[test]
fn イベントは_message_として流れる() {
    let mut app = app();
    app.world_mut()
        .write_message(SubmitCommand::<Rules>::new(Command::Spawn {
            team: Team::Red,
            kind: Kind::Archer,
            x: 100,
            y: 200,
        }));
    app.update();
    app.update();
    let log = &app.world().resource::<Log>().0;
    assert!(
        log.iter().any(|e| matches!(
            e,
            Event::Spawned {
                team: Team::Red,
                ..
            }
        )),
        "{log:?}"
    );
}

#[test]
fn 写しのエンティティは状態と一致し_倒れたら消える() {
    let mut app = app();
    for command in commands() {
        app.world_mut()
            .write_message(SubmitCommand::<Rules>::new(command));
    }
    for _ in 0..200 {
        app.update();
        let state = app.world().resource::<Sim<Rules>>().state().clone();
        let views: BTreeMap<UnitId, Pos> = app
            .world_mut()
            .query::<&View>()
            .iter(app.world())
            .map(|v| (v.id, v.pos))
            .collect();
        let expected: BTreeMap<UnitId, Pos> = state.units().iter().map(|u| (u.id, u.pos)).collect();
        assert_eq!(
            views,
            expected,
            "tick {}",
            app.world().resource::<Sim<Rules>>().tick()
        );
    }
    // 戦いが決着して、倒れたユニットは写しからも消えている
    let remaining = app.world().resource::<Sim<Rules>>().state().units().len();
    assert!(remaining < 2, "決着していない: {remaining}");
}

/// 既定の `FixedUpdate` で回すアプリ。ティックは `hz`、1回の `update` で時間が `frame` だけ進む。
fn fixed_app(hz: f64, frame: Duration) -> App {
    let mut app = App::new();
    app.add_plugins(TimePlugin)
        .insert_resource(Time::<Fixed>::from_hz(hz))
        .insert_resource(TimeUpdateStrategy::ManualDuration(frame))
        .add_plugins(OmochaboxDefault::<Rules>::default())
        .add_plugins(ProjectPlugin::<Rules, _>::new(Projection::default()))
        .init_resource::<Log>()
        .add_systems(Update, collect);
    app
}

fn tick(app: &App) -> u64 {
    app.world().resource::<Sim<Rules>>().tick()
}

#[test]
fn 実機の_fixed_update_ではティックの数が経過時間で決まる() {
    // 30Hz のティックを 10ms ごとの画面の更新で回す(3〜4回の更新に1回ティックが進む)
    let mut app = fixed_app(30.0, Duration::from_millis(10));
    let mut ticks_seen = Vec::new();
    for _ in 0..101 {
        app.update();
        ticks_seen.push(tick(&app));
    }
    // 最初の更新は時間が進まないので、100回 × 10ms = 1秒ぶん = 30 ティック
    assert_eq!(tick(&app), 30, "{ticks_seen:?}");
    // 1回の更新で進むのは 0 か 1 ティック
    assert!(
        ticks_seen.windows(2).all(|w| w[1] - w[0] <= 1),
        "{ticks_seen:?}"
    );

    // 遅い更新(100ms)では、1回の更新で溜まったぶんのティックをまとめて進める
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    app.update();
    assert_eq!(tick(&app), 33);
}

#[test]
fn 実機の_fixed_update_でもティックの間に出したコマンドは落ちず一度だけ適用される() {
    // 画面の更新(10ms)ごとにコマンドを出す。ティックが進まない更新で出したものも次のティックで適用される
    let mut app = fixed_app(30.0, Duration::from_millis(10));
    app.update();
    for i in 0..10 {
        app.world_mut()
            .write_message(SubmitCommand::<Rules>::new(Command::Spawn {
                team: Team::Red,
                kind: Kind::Infantry,
                x: 100 + 40 * i,
                y: 100,
            }));
        app.update();
    }
    for _ in 0..10 {
        app.update();
    }
    let sim = app.world().resource::<Sim<Rules>>();
    assert_eq!(sim.state().units().len(), 10);
    let spawned = app
        .world()
        .resource::<Log>()
        .0
        .iter()
        .filter(|e| matches!(e, Event::Spawned { .. }))
        .count();
    assert_eq!(spawned, 10, "イベントも一度ずつ流れる");
}

#[test]
fn 実機の_fixed_update_でも素のランタイムと同じ状態と写しになる() {
    // 遅い更新(1回で 3〜4 ティック)でも、コマンドをティックの順に適用した素のランタイムと一致する
    let mut app = fixed_app(30.0, Duration::from_millis(110));
    app.update();
    for command in commands() {
        app.world_mut()
            .write_message(SubmitCommand::<Rules>::new(command));
    }
    for _ in 0..30 {
        app.update();
    }
    let mut plain = ValueRuntime::<Rules>::default();
    for command in commands() {
        plain.command(command);
    }
    while plain.tick() < tick(&app) {
        plain.step();
    }
    let sim = app.world().resource::<Sim<Rules>>();
    assert_eq!(sim.state(), plain.state());
    let state = sim.state().clone();
    let views: BTreeMap<UnitId, Pos> = app
        .world_mut()
        .query::<&View>()
        .iter(app.world())
        .map(|v| (v.id, v.pos))
        .collect();
    let expected: BTreeMap<UnitId, Pos> = state.units().iter().map(|u| (u.id, u.pos)).collect();
    assert_eq!(views, expected);
}
