//! 階の生成の検査(SPEC 11 章 I-09・I-11、U-07)。

use game_roguelike_delve::delve::check::check_level;
use game_roguelike_delve::delve::data::Dir;
use game_roguelike_delve::delve::gen::generate;
use game_roguelike_delve::delve::rules::{Command, Rules};
use game_roguelike_delve::delve::Dungeon;
use omochabox::RuleSet;

/// I-09: 通れるマスはすべて階段から届き、階段は部屋の内側、出発位置は Floor。部屋数の最小も確かめる(U-07)。
#[test]
fn 生成した階はすべての通れるマスが階段から届く() {
    let mut min_rooms = usize::MAX;
    for seed in 0..1000u64 {
        for floor in 1..=10u8 {
            let level = generate(seed, floor, 1);
            match check_level(&level) {
                Ok(rooms) => min_rooms = min_rooms.min(rooms),
                Err(e) => panic!("seed={seed} floor={floor}: {e}"),
            }
        }
    }
    assert!(min_rooms >= 7, "部屋が {min_rooms} つの階がある(U-07)");
}

/// 同じ (seed, 階) なら同じ階になる(生成は生成用の乱数だけを使う)。
#[test]
fn 生成は_seed_と階だけで決まる() {
    for seed in [0u64, 1, 42, 999] {
        for floor in 1..=10u8 {
            let a = generate(seed, floor, 1);
            let b = generate(seed, floor, 50);
            assert_eq!(a.map, b.map);
            assert_eq!(a.items, b.items);
            assert_eq!(a.traps, b.traps);
            assert_eq!(a.monsters.len(), b.monsters.len());
            assert_eq!(b.next_id - a.next_id, 49);
        }
    }
}

fn run(commands: &[Command]) -> Dungeon {
    let mut d = Dungeon::default();
    for c in commands {
        d = Rules::handle(d, c.clone()).state;
    }
    d
}

/// I-11: 同じ seed なら、途中の操作を変えても `warp 3` の後の階が同じ。
#[test]
fn 途中の操作を変えても次の階は同じ() {
    for seed in [3u64, 42, 777] {
        let mut a = vec![Command::Start { seed }];
        let mut b = vec![Command::Start { seed }];
        for i in 0..4 {
            a.push(Command::Wait);
            b.push(Command::Move {
                dir: Dir::ALL[i % 8],
            });
        }
        a.push(Command::Warp { floor: 3 });
        b.push(Command::Warp { floor: 3 });
        let (da, db) = (run(&a), run(&b));
        assert!(da.finished().is_none() && db.finished().is_none());
        assert_ne!(da.turn(), 0);
        assert_eq!(da.floor(), 3);
        assert_eq!(da.layout(), db.layout(), "seed={seed}");
    }
}
