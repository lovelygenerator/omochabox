//! grid-delta: 大きな状態を速く・軽く扱う2つの工夫。
//!
//! 1. **格子**: 「いちばん近い相手」を全員と比べず、1ティックごとに作る一様な格子(1マス = `SIGHT`)で探す。
//!    格子は状態に持たない一時データ。結果は全員を調べる探索と同一(テストで確かめる)
//! 2. **差分**: 状態に `omochabox::Diff` を実装すると、`Tracked` が「変わった部分だけ」を溜め、
//!    `Replica` が差分だけで状態を再現できる(通信・描画側の写しの更新に向く)
//!
//! 整数だけで書き、反復順が決まる `BTreeMap` を使う(`HashMap` は使わない)。

use omochabox::Diff;
use std::collections::BTreeMap;

/// 見える距離。格子の1マスの大きさでもある。
pub const SIGHT: i32 = 10;

/// 点。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dot {
    /// 生成順に 1, 2, … と振る
    pub id: u32,
    /// x 座標
    pub x: i32,
    /// y 座標
    pub y: i32,
}

/// 点の群れ。id の昇順で持つ(点は増えるだけで、減らない)。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Swarm {
    dots: Vec<Dot>,
}

impl Swarm {
    /// 全員(id の昇順)。
    pub fn dots(&self) -> &[Dot] {
        &self.dots
    }
}

/// 距離の2乗(オーバーフローしないよう 64bit)。
fn dist2(a: &Dot, b: &Dot) -> i64 {
    let dx = i64::from(a.x) - i64::from(b.x);
    let dy = i64::from(a.y) - i64::from(b.y);
    dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
}

/// 「`me` に最も近い、見える距離内の別の点」の候補として `other` が適格か、と比べるための鍵。
fn key(me: &Dot, other: &Dot) -> Option<(i64, u32)> {
    let d = dist2(me, other);
    (other.id != me.id && d <= i64::from(SIGHT) * i64::from(SIGHT)).then_some((d, other.id))
}

/// 全員と比べる探索(基準になる遅い実装)。
pub fn nearest_brute(dots: &[Dot], me: &Dot) -> Option<Dot> {
    dots.iter()
        .filter_map(|o| key(me, o).map(|k| (k, *o)))
        .min_by_key(|(k, _)| *k)
        .map(|(_, o)| o)
}

/// 1ティックごとに作る一様格子(1マス = `SIGHT`)。状態には持たない。
pub struct Grid {
    cells: BTreeMap<(i32, i32), Vec<Dot>>,
}

fn cell_of(v: i32) -> i32 {
    v.div_euclid(SIGHT)
}

impl Grid {
    /// 全員を格子に入れる。
    pub fn build(dots: &[Dot]) -> Grid {
        let mut cells: BTreeMap<(i32, i32), Vec<Dot>> = BTreeMap::new();
        for d in dots {
            cells
                .entry((cell_of(d.x), cell_of(d.y)))
                .or_default()
                .push(*d);
        }
        Grid { cells }
    }

    /// 自分のマスと隣り合う8マスだけを調べる(見える距離は1マス以内なので、これで漏れない)。
    pub fn nearest(&self, me: &Dot) -> Option<Dot> {
        let (cx, cy) = (cell_of(me.x), cell_of(me.y));
        let mut best: Option<((i64, u32), Dot)> = None;
        for gx in cx - 1..=cx + 1 {
            for gy in cy - 1..=cy + 1 {
                for o in self.cells.get(&(gx, gy)).into_iter().flatten() {
                    if let Some(k) = key(me, o) {
                        let better = match &best {
                            None => true,
                            Some((b, _)) => k < *b,
                        };
                        if better {
                            best = Some((k, *o));
                        }
                    }
                }
            }
        }
        best.map(|(_, o)| o)
    }
}

/// 1歩ぶん相手に近づく。
fn step_toward(from: &Dot, to: &Dot) -> Dot {
    Dot {
        id: from.id,
        x: from.x + (to.x - from.x).signum(),
        y: from.y + (to.y - from.y).signum(),
    }
}

/// 起きたこと。移動は点ごとにイベントにせず、動いた数だけを返す(状態を読めば位置は分かる)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 点が増えた
    Joined { id: u32 },
    /// 動いた点の数
    Gathered { moved: u32 },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Swarm, Event>;

/// 同時解決: 全員の行き先をステップ開始時点の状態で決めてから、まとめて動かす。
/// `nearest` は「いちばん近い点」の探し方(格子か全員か)。
fn gather_with(state: Swarm, nearest: impl Fn(&Dot) -> Option<Dot>) -> Outcome {
    let mut moved = 0;
    let dots: Vec<Dot> = state
        .dots
        .iter()
        .map(|d| match nearest(d) {
            Some(target) => {
                let next = step_toward(d, &target);
                if next != *d {
                    moved += 1;
                }
                next
            }
            None => *d,
        })
        .collect();
    let events = if moved > 0 {
        vec![Event::Gathered { moved }]
    } else {
        Vec::new()
    };
    Outcome {
        state: Swarm { dots },
        events,
    }
}

/// 全員と比べる版(格子の結果と同じになることを確かめるための基準)。ルールではない。
pub fn gather_brute(state: Swarm) -> Outcome {
    let all = state.dots.clone();
    gather_with(state, |d| nearest_brute(&all, d))
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 点を足す。
    #[rule(command)]
    pub fn spawn(state: Swarm, x: i32, y: i32) -> Outcome {
        let id = state.dots.len() as u32 + 1;
        let mut dots = state.dots;
        dots.push(Dot { id, x, y });
        Outcome::only_event(Swarm { dots }, Event::Joined { id })
    }

    /// 毎ステップ、全員が見える距離でいちばん近い点に1歩近づく。近い点は格子で探す。
    #[rule(on_step, order = 1)]
    pub fn gather(state: Swarm) -> Outcome {
        let grid = Grid::build(&state.dots);
        gather_with(state, |d| grid.nearest(d))
    }
}

/// 差分: 変わった点と、増えた点(id の昇順)。点は減らないので、これだけで足りる。
impl Diff for Swarm {
    type Delta = Vec<Dot>;

    fn diff(old: &Self, new: &Self) -> Option<Vec<Dot>> {
        let changed: Vec<Dot> = new
            .dots
            .iter()
            .enumerate()
            .filter(|(i, d)| old.dots.get(*i) != Some(d))
            .map(|(_, d)| *d)
            .collect();
        (!changed.is_empty()).then_some(changed)
    }

    fn apply(&mut self, delta: &Vec<Dot>) {
        for d in delta {
            let i = d.id as usize - 1;
            match self.dots.get_mut(i) {
                Some(slot) => *slot = *d,
                None => self.dots.push(*d),
            }
        }
    }
}
