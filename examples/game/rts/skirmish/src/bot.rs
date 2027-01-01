//! 遊び手(SPEC 12 章)。ルールではなく、ルールの外から陣営を動かす純粋な関数。
//! テスト(`tests/common` の `Match`)と画面(`view/` の相手役)が使う。自分の見え方(`view`)だけを読む。

use omochabox::Arg;

use crate::skirmish::rules::Command;
use crate::skirmish::{can_order, can_train, view, Battlefield, Kind, Order, Role, Team, View};

/// 遊び手の作戦(SPEC 12 章)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strategy {
    /// 歩兵だけを作り、3体そろうたびに攻める
    Rush,
    /// 3種を順に作り、6体で攻める
    Mixed,
    /// 見えている相手の種類に有利な種類を作り、12体で攻める
    Counter,
    /// 弓兵と歩兵を交互に作り、拠点の前で守る。12体そろったら攻める
    Turtle,
}

impl Strategy {
    pub const ALL: [Strategy; 4] = [
        Strategy::Rush,
        Strategy::Mixed,
        Strategy::Counter,
        Strategy::Turtle,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Strategy::Rush => "rush",
            Strategy::Mixed => "mixed",
            Strategy::Counter => "counter",
            Strategy::Turtle => "turtle",
        }
    }

    /// 攻めに出る数。
    fn wave(self) -> usize {
        match self {
            Strategy::Rush => 3,
            Strategy::Mixed => 6,
            Strategy::Counter | Strategy::Turtle => 12,
        }
    }
}

/// 1つの陣営の遊び手。自分の見え方(`view`)だけを読む。
/// 1ティックに考えるのは1回まで。進撃は待機中の全員に同じティックで出す(人が範囲で選んで1回右クリックするのと同じ)。
pub struct Bot {
    pub team: Team,
    pub strategy: Strategy,
    made: usize,
    last: Option<u32>,
    /// 同じティックのうちに出す残りの指示(人が範囲で選んで1回右クリックするのと同じ)
    pending: Vec<Command>,
}

impl Bot {
    pub fn new(team: Team, strategy: Strategy) -> Self {
        Bot {
            team,
            strategy,
            made: 0,
            last: None,
            pending: Vec::new(),
        }
    }

    pub fn reset(&mut self) {
        self.made = 0;
        self.last = None;
        self.pending.clear();
    }

    fn next_kind(&self, v: &View) -> Kind {
        match self.strategy {
            Strategy::Rush => Kind::Infantry,
            Strategy::Mixed => Kind::ALL[self.made % 3],
            Strategy::Turtle => [Kind::Archer, Kind::Infantry][self.made % 2],
            Strategy::Counter => {
                let mut seen = [0usize; 3];
                for u in v.units_of(self.team.other()) {
                    seen[Kind::ALL.iter().position(|k| *k == u.kind).unwrap_or(0)] += 1;
                }
                let most = (0..3).max_by_key(|&i| (seen[i], 3 - i)).unwrap_or(0);
                if seen[most] == 0 {
                    return Kind::ALL[self.made % 3];
                }
                let target = Kind::ALL[most];
                Kind::ALL
                    .iter()
                    .copied()
                    .find(|k| k.def().beats == target)
                    .unwrap_or(Kind::Infantry)
            }
        }
    }

    /// 次のコマンド(出さないなら `None`)。
    /// `ready` は「このティックに考えるか」(呼ぶ側が決める。テストは乱数、画面は時間)。
    pub fn decide(&mut self, ready: bool, s: &Battlefield) -> Option<Command> {
        if s.verdict().is_some() {
            return None;
        }
        if let Some(c) = self.pending.pop() {
            return Some(c);
        }
        if self.last == Some(s.tick()) || !ready {
            return None;
        }
        let v = view(s, Some(Role::Seat(self.team)));
        let command = self.choose(s, &v)?;
        self.last = Some(s.tick());
        if matches!(command, Command::Train { .. }) {
            self.made += 1;
        }
        Some(command)
    }

    fn choose(&mut self, s: &Battlefield, v: &View) -> Option<Command> {
        let team = self.team;
        // 生産: 列が空のときだけ頼む(お金をためすぎない程度に)
        let kind = self.next_kind(v);
        let queue_len = v.bases[team.index()]
            .queue
            .as_ref()
            .map_or(0, |q| q.0.len());
        if queue_len < 2 && can_train(s, team, kind).is_ok() {
            return Some(Command::Train { team, kind });
        }
        let mine: Vec<_> = v.units_of(team).collect();
        let enemy = team.other().base_pos();
        // 攻めに出す: 待機している数が波の数に届いたら、待機中の全員に同じティックで進撃を出す
        let idle: Vec<_> = mine
            .iter()
            .filter(|u| u.order == Order::Idle && u.chasing.is_none())
            .collect();
        if idle.len() >= self.strategy.wave() {
            self.pending = idle
                .iter()
                .filter(|u| can_order(s, team, u.id).is_ok())
                .map(|u| Command::Attack {
                    team,
                    unit: u.id,
                    x: enemy.x,
                    y: enemy.y,
                })
                .collect();
            return self.pending.pop();
        }
        // 守り: 亀は集合地点の前に並べる
        if self.strategy == Strategy::Turtle {
            let guard = team.rally();
            let dx = if team == Team::Red { 60 } else { -60 };
            // 並ぶ位置は自分のユニットの中での順番で決める(id は陣営で偏るので使わない)
            let slot = |id| mine.iter().position(|m| m.id == id).unwrap_or(0) as i32 % 5 - 2;
            if let Some(u) = idle
                .iter()
                .find(|u| u.pos.x != guard.x + dx || u.pos.y != guard.y + slot(u.id) * 25)
            {
                let y = guard.y + slot(u.id) * 25;
                return Some(Command::Move {
                    team,
                    unit: u.id,
                    x: guard.x + dx,
                    y,
                });
            }
        }
        None
    }
}
