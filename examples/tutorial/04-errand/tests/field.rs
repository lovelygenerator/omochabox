//! 森の関数(SPEC 1.3 の「関数に切り出す」)は、ルール集合を通さずに単体で確かめられる。

use omochabox::Arg;
use tutorial_errand::field::{self, Dir, Pos, Tile};

#[test]
fn 地図の入口とヌシの位置() {
    assert_eq!(field::town_pos(), Pos { x: 2, y: 0 });
    assert_eq!(field::boss_pos(), Pos { x: 4, y: 4 });
    assert_eq!(field::tile(field::ENTRY), Tile::Grass);
}

#[test]
fn 壁と森の外へは歩けず入口とヌシのマスへは歩ける() {
    assert_eq!(field::step(field::ENTRY, Dir::Left), None);
    assert_eq!(field::step(Pos { x: 0, y: 0 }, Dir::Down), None);
    assert_eq!(
        field::step(field::ENTRY, Dir::Down),
        Some((field::town_pos(), Tile::Town))
    );
    assert_eq!(
        field::step(Pos { x: 4, y: 3 }, Dir::Up),
        Some((field::boss_pos(), Tile::Boss))
    );
}

#[test]
fn 草むらはすべて入口からつながっている() {
    // 幅優先で入口から届くマスを数え、立てるマスの数と比べる
    let mut seen = vec![field::ENTRY];
    let mut i = 0;
    while i < seen.len() {
        let p = seen[i];
        i += 1;
        for &d in Dir::ALL {
            if let Some((q, t)) = field::step(p, d) {
                if t != Tile::Town && !seen.contains(&q) {
                    seen.push(q);
                }
            }
        }
    }
    let standable = (0..field::H)
        .flat_map(|y| (0..field::W).map(move |x| Pos { x, y }))
        .filter(|&p| field::standable(p))
        .count();
    assert_eq!(seen.len(), standable);
}
