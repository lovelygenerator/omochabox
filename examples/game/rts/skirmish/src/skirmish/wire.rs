//! 小競り合いの状態の直列化(`Wire`)と差分(`Diff`)。通信・保存・レプリカ用。
//! 状態の非公開フィールドを読み書きするため、`skirmish` の子モジュールに置く。

use super::{Base, Battlefield, Kind, Order, Pos, Team, Unit, UnitId, Verdict};
use crate::Hp;
use omochabox::wire::{Reader, Wire, WireError, Writer};
use omochabox::Diff;

fn bad(what: &'static str, word: &str) -> WireError {
    WireError::BadWord {
        what,
        word: word.to_string(),
    }
}

impl Wire for UnitId {
    fn encode(&self, w: &mut Writer) {
        self.0.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(UnitId(u32::decode(r)?))
    }
}

impl Wire for Hp {
    fn encode(&self, w: &mut Writer) {
        self.0.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Hp(u32::decode(r)?))
    }
}

/// 台本の名前で読み書きする列挙(`derive(Arg)`)。
macro_rules! wire_by_name {
    ($($t:ty => $what:literal),*) => {$(
        impl Wire for $t {
            fn encode(&self, w: &mut Writer) {
                w.word(self);
            }
            fn decode(r: &mut Reader) -> Result<Self, WireError> {
                r.parse($what)
            }
        }
    )*};
}

wire_by_name!(Team => "陣営", Kind => "ユニットの種類");

impl Wire for Verdict {
    fn encode(&self, w: &mut Writer) {
        w.word(self.label());
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        match r.word()? {
            "red_win" => Ok(Verdict::RedWin),
            "blue_win" => Ok(Verdict::BlueWin),
            "draw" => Ok(Verdict::Draw),
            other => Err(bad("決着", other)),
        }
    }
}

impl Wire for Base {
    fn encode(&self, w: &mut Writer) {
        self.hp.encode(w);
        self.money.encode(w);
        self.queue.encode(w);
        self.progress.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Base {
            hp: Wire::decode(r)?,
            money: Wire::decode(r)?,
            queue: Wire::decode(r)?,
            progress: Wire::decode(r)?,
        })
    }
}

impl Wire for Pos {
    fn encode(&self, w: &mut Writer) {
        self.x.encode(w);
        self.y.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Pos {
            x: i32::decode(r)?,
            y: i32::decode(r)?,
        })
    }
}

impl Wire for Order {
    fn encode(&self, w: &mut Writer) {
        match self {
            Order::Idle => w.word("idle"),
            Order::MoveTo(p) => {
                w.word("move");
                p.encode(w);
            }
            Order::AttackMove(p) => {
                w.word("attack");
                p.encode(w);
            }
        }
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        match r.word()? {
            "idle" => Ok(Order::Idle),
            "move" => Ok(Order::MoveTo(Pos::decode(r)?)),
            "attack" => Ok(Order::AttackMove(Pos::decode(r)?)),
            other => Err(bad("指示", other)),
        }
    }
}

impl Wire for Unit {
    fn encode(&self, w: &mut Writer) {
        self.id.encode(w);
        self.team.encode(w);
        self.kind.encode(w);
        self.pos.encode(w);
        self.hp.encode(w);
        self.order.encode(w);
        self.cooldown.encode(w);
        self.chasing.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Unit {
            id: Wire::decode(r)?,
            team: Wire::decode(r)?,
            kind: Wire::decode(r)?,
            pos: Wire::decode(r)?,
            hp: Wire::decode(r)?,
            order: Wire::decode(r)?,
            cooldown: Wire::decode(r)?,
            chasing: Wire::decode(r)?,
        })
    }
}

impl Wire for Battlefield {
    fn encode(&self, w: &mut Writer) {
        self.tick.encode(w);
        self.bases.encode(w);
        self.next_id.encode(w);
        self.units.encode(w);
        self.verdict.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        let tick = u32::decode(r)?;
        let bases: [Base; 2] = Wire::decode(r)?;
        let next_id = u32::decode(r)?;
        let units: Vec<Unit> = Wire::decode(r)?;
        let verdict = Wire::decode(r)?;
        // 不変条件(id の昇順・重複なし・最大の id が next_id 以下)を満たさない入力は受け付けない
        if units.windows(2).any(|p| p[0].id >= p[1].id)
            || units.last().is_some_and(|u| u.id.0 > next_id)
        {
            return Err(bad("戦場の不変条件", "units"));
        }
        Ok(Battlefield {
            tick,
            bases,
            units,
            next_id,
            verdict,
        })
    }
}

/// 戦場の差分: ティック・拠点・決着(小さいので丸ごと)と、現れた・変わったユニット、倒れたユニット。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct BattlefieldDelta {
    /// 差分を当てたあとのティック
    pub tick: u32,
    /// 差分を当てたあとの拠点
    pub bases: [Base; 2],
    /// 差分を当てたあとの決着
    pub verdict: Option<Verdict>,
    /// 現れた・変わったユニット(id の昇順)
    pub changed: Vec<Unit>,
    /// 取り除かれたユニット(id の昇順)
    pub removed: Vec<UnitId>,
    /// 差分を当てたあとの `next_id`
    pub next_id: u32,
}

impl Wire for BattlefieldDelta {
    fn encode(&self, w: &mut Writer) {
        self.tick.encode(w);
        self.bases.encode(w);
        self.verdict.encode(w);
        self.next_id.encode(w);
        self.changed.encode(w);
        self.removed.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(BattlefieldDelta {
            tick: Wire::decode(r)?,
            bases: Wire::decode(r)?,
            verdict: Wire::decode(r)?,
            next_id: Wire::decode(r)?,
            changed: Wire::decode(r)?,
            removed: Wire::decode(r)?,
        })
    }
}

impl Diff for Battlefield {
    type Delta = BattlefieldDelta;

    fn diff(old: &Self, new: &Self) -> Option<BattlefieldDelta> {
        // どちらも id の昇順なので、並べて1回なめれば済む
        let mut delta = BattlefieldDelta {
            tick: new.tick,
            bases: new.bases.clone(),
            verdict: new.verdict,
            next_id: new.next_id,
            ..Default::default()
        };
        let (mut i, mut j) = (0, 0);
        while i < old.units.len() || j < new.units.len() {
            match (old.units.get(i), new.units.get(j)) {
                (Some(o), Some(n)) if o.id == n.id => {
                    if o != n {
                        delta.changed.push(*n);
                    }
                    i += 1;
                    j += 1;
                }
                (Some(o), Some(n)) if o.id < n.id => {
                    delta.removed.push(o.id);
                    i += 1;
                }
                (Some(o), None) => {
                    delta.removed.push(o.id);
                    i += 1;
                }
                (_, Some(n)) => {
                    delta.changed.push(*n);
                    j += 1;
                }
                (None, None) => unreachable!(),
            }
        }
        let unchanged = delta.changed.is_empty()
            && delta.removed.is_empty()
            && old.next_id == new.next_id
            && old.tick == new.tick
            && old.bases == new.bases
            && old.verdict == new.verdict;
        (!unchanged).then_some(delta)
    }

    fn apply(&mut self, delta: &BattlefieldDelta) {
        self.units
            .retain(|u| delta.removed.binary_search(&u.id).is_err());
        for unit in &delta.changed {
            match self.units.binary_search_by_key(&unit.id, |u| u.id) {
                Ok(i) => self.units[i] = *unit,
                Err(i) => self.units.insert(i, *unit),
            }
        }
        self.next_id = delta.next_id;
        self.tick = delta.tick;
        self.bases = delta.bases.clone();
        self.verdict = delta.verdict;
    }
}
