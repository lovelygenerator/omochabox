//! 計算式(SPEC 7 章 K-01〜K-03)を、局面を作って1手ずつ確かめる(`Driver`)。

use omochabox_runtime::testing::Driver;
use tutorial_frog::check;
use tutorial_frog::frog::rules::{Command, Rules};
use tutorial_frog::frog::{Crossing, Dir, Event, Fly, Pos};

fn driver() -> Driver<'static, Rules> {
    Driver::<Rules>::new(Crossing::new(3)).check(|_, before, after, _| {
        check::transition(before, after)?;
        check::invariants(after)
    })
}

const UP: Command = Command::Hop { dir: Dir::Up };

#[test]
fn 前進の得点はその命で初めて着いた行ごとに10点() {
    let mut d = driver();
    d.command(UP); // (6,1)
    d.command(Command::Hop { dir: Dir::Down });
    d.command(UP); // 同じ行にもう一度着いても増えない
    assert_eq!(d.state().score, 10);
}

#[test]
fn 巣の得点は50と残り時間の半分でとんぼがいれば100足す() {
    let mut d = driver();
    let s = d.state_mut();
    s.frog = Pos { x: 1, y: 9 };
    s.best_y = 9;
    s.time_left = 101;
    let events = d.command(UP).to_vec();
    assert!(events.contains(&Event::NestFilled { nest: 0, bonus: 0 }));
    // K-01 の 10 + K-02 の 50 + 101 / 2
    assert_eq!(d.state().score, 10 + 50 + 50);

    let s = d.state_mut();
    s.frog = Pos { x: 4, y: 9 };
    s.best_y = 9;
    s.time_left = 200;
    s.dragonfly = Some(Fly { nest: 1, left: 5 });
    let events = d.command(UP).to_vec();
    assert!(events.contains(&Event::NestFilled {
        nest: 1,
        bonus: 100
    }));
    assert_eq!(d.state().score, 110 + 10 + 50 + 100 + 100);
    assert_eq!(d.state().dragonfly, None);
}

#[test]
fn 巣を全部うめると残機ごとに100点() {
    let mut d = driver();
    let s = d.state_mut();
    s.nests = [true, true, true, false];
    s.lives = 2;
    s.frog = Pos { x: 11, y: 9 };
    s.best_y = 9;
    s.time_left = 0;
    d.command(UP);
    assert_eq!(d.state().score, 10 + 50 + 2 * 100);
    assert!(d.events().contains(&Event::Finished {
        result: tutorial_frog::frog::End::Clear
    }));
}
