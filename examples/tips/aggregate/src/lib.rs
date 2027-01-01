//! aggregate: 複数の個体を持つ集約と、同時解決。
//!
//! - **個体のルール**は個体だけを見る純粋関数(`Unit::take_damage`)。1体ぶんだけでテストできる
//! - **複数の個体にまたがる判断**(だれを狙うか)は、集約のメソッド(`Battle::target_of`。ドメインサービス)に置く
//! - **同時解決**: ステップ開始時点の状態で全員の判断を決めてから、まとめて適用する。
//!   先に処理した個体の結果が、あとの個体の判断に影響しない(処理順に依らない)

/// 個体の ID。生成順に 1, 2, … と振り、再利用しない。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct UnitId(pub u32);

/// 個体。個体のルールはこの型だけを見る。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Unit {
    /// ID
    pub id: UnitId,
    /// 体力(0 で倒れる)
    pub hp: u32,
    /// 1回の攻撃の強さ
    pub atk: u32,
}

impl Unit {
    /// 【個体のルール】ダメージを受ける。体力は 0 で止まる。
    pub fn take_damage(self, amount: u32) -> Unit {
        Unit {
            hp: self.hp.saturating_sub(amount),
            ..self
        }
    }

    /// 倒れているか。
    pub fn is_down(&self) -> bool {
        self.hp == 0
    }
}

/// 集約: 全員を id の昇順で持つ。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Battle {
    units: Vec<Unit>,
    next_id: u32,
}

impl Battle {
    /// 全員(id の昇順)。
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    /// 【ドメインサービス】`me` 以外で最も体力の低い相手(同じなら id の小さいほう)。
    pub fn target_of(&self, me: UnitId) -> Option<UnitId> {
        self.units
            .iter()
            .filter(|u| u.id != me)
            .min_by_key(|u| (u.hp, u.id))
            .map(|u| u.id)
    }
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 参加した
    Joined { id: UnitId },
    /// 攻撃が当たった
    Struck {
        from: UnitId,
        to: UnitId,
        damage: u32,
    },
    /// 倒れた
    Fell { id: UnitId },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Battle, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 参加する。
    #[rule(command)]
    pub fn spawn(state: Battle, hp: u32, atk: u32) -> Outcome {
        let id = UnitId(state.next_id + 1);
        let mut units = state.units;
        units.push(Unit { id, hp, atk });
        Outcome::only_event(
            Battle {
                units,
                next_id: id.0,
            },
            Event::Joined { id },
        )
    }

    /// 毎ステップ、全員が同時に最も弱い相手を殴る。
    #[rule(on_step, order = 1)]
    pub fn strike(state: Battle) -> Outcome {
        // 1. ステップ開始時点の状態で、全員の判断を決める(状態はまだ変えない)
        let blows: Vec<(UnitId, UnitId, u32)> = state
            .units
            .iter()
            .filter_map(|u| state.target_of(u.id).map(|to| (u.id, to, u.atk)))
            .collect();

        // 2. まとめて適用する。倒れた個体も、この時点の判断どおりに殴っている(同時に倒れうる)
        let mut units = state.units;
        let mut events = Vec::new();
        for &(from, to, damage) in &blows {
            let target = units
                .iter_mut()
                .find(|u| u.id == to)
                .expect("判断した相手は存在する");
            *target = target.take_damage(damage);
            events.push(Event::Struck { from, to, damage });
        }

        // 3. 倒れた個体を取り除く
        for u in units.iter().filter(|u| u.is_down()) {
            events.push(Event::Fell { id: u.id });
        }
        units.retain(|u| !u.is_down());
        Outcome {
            state: Battle {
                units,
                next_id: state.next_id,
            },
            events,
        }
    }
}
