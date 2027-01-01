//! 役割ごとの見え方(SPEC 6 章)。遊び手・画面・`show` はここだけを見る。

use super::{Battlefield, Kind, Team, Unit, Verdict};
use crate::Hp;

/// 役割(`omochabox::Visibility::Role`): 観戦者と各陣営。審判は役割に含めない(`None`)。
/// 名前は `spectator` / `red` / `blue`(台本の `#!as`・CLI の `--as` と同じ表記)。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "役割")]
pub enum Role {
    /// 観戦者(霧なし。全部見える)
    Spectator,
    /// 陣営(自分のものと、視界の中の相手)
    Seat(Team),
}

/// 拠点の見え方。位置と体力は誰にでも見える(U-01)。お金と生産の列は自分だけ。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BaseView {
    /// 体力
    pub hp: Hp,
    /// お金(見えないときは `None`)
    pub money: Option<u32>,
    /// 生産の列と、先頭の進み具合(見えないときは `None`)
    pub queue: Option<(Vec<Kind>, u32)>,
}

/// ある役割から見た戦場。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct View {
    /// ティック
    pub tick: u32,
    /// 拠点(red, blue の順)
    pub bases: [BaseView; 2],
    /// 見えるユニット(id の昇順)
    pub units: Vec<Unit>,
    /// 決着
    pub verdict: Option<Verdict>,
}

impl View {
    /// 見えるユニットのうち、その陣営のもの。
    pub fn units_of(&self, team: Team) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(move |u| u.team == team)
    }
}

/// `role` から見た戦場。`None` は審判(全部見える)。
pub fn view(state: &Battlefield, role: Option<Role>) -> View {
    let me = match role {
        Some(Role::Seat(team)) => Some(team),
        _ => None,
    };
    let base = |team: Team| {
        let b = state.base(team);
        let mine = me.is_none_or(|m| m == team);
        BaseView {
            hp: b.hp,
            money: mine.then_some(b.money),
            queue: mine.then(|| (b.queue.clone(), b.progress)),
        }
    };
    View {
        tick: state.tick(),
        bases: [base(Team::Red), base(Team::Blue)],
        units: state
            .units()
            .iter()
            .filter(|u| me.is_none_or(|m| u.team == m || state.sees(m, u.pos)))
            .copied()
            .collect(),
        verdict: state.verdict(),
    }
}
