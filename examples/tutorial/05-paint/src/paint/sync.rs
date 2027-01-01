//! 通信で揃えるための、状態の写し(`Wire`)と差分(`Diff`)。
//!
//! ルールそのものではない。途中参加の観戦者に状態を1行で送り(`Snapshot`)、その後は差分だけで
//! 写し(`delta::Replica`)を進めるために使う。通信そのもの(`Lockstep`・`Transport`)は runtime の側にあり、
//! ここはそれを知らない(純粋なルールのクレートのまま)。

use omochabox::wire::{Reader, Wire, WireError, Writer};
use omochabox::{Diff, Rng};

use super::{Board, Brush, Cell, Dir, Paint, Phase, Pos, Seat};

impl Wire for Cell {
    fn encode(&self, w: &mut Writer) {
        let code: u8 = match self {
            Cell::Empty => 0,
            Cell::Painted(s) => 1 + s.0,
            Cell::Rock => 3,
        };
        code.encode(w);
    }

    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(match u8::decode(r)? {
            0 => Cell::Empty,
            1 => Cell::Painted(Seat::P1),
            2 => Cell::Painted(Seat::P2),
            _ => Cell::Rock,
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
            x: Wire::decode(r)?,
            y: Wire::decode(r)?,
        })
    }
}

impl Wire for Brush {
    fn encode(&self, w: &mut Writer) {
        self.at.encode(w);
        w.word(self.dir);
        w.word(self.next_dir);
        self.dash.encode(w);
        self.cooldown.encode(w);
    }

    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Brush {
            at: Wire::decode(r)?,
            dir: r.parse::<Dir>("向き")?,
            next_dir: r.parse::<Dir>("向き")?,
            dash: Wire::decode(r)?,
            cooldown: Wire::decode(r)?,
        })
    }
}

impl Wire for Phase {
    fn encode(&self, w: &mut Writer) {
        let code: u8 = match self {
            Phase::Ready => 0,
            Phase::Playing => 1,
            Phase::Finished => 2,
        };
        code.encode(w);
    }

    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(match u8::decode(r)? {
            0 => Phase::Ready,
            1 => Phase::Playing,
            _ => Phase::Finished,
        })
    }
}

impl Wire for Paint {
    fn encode(&self, w: &mut Writer) {
        self.phase.encode(w);
        self.tick.encode(w);
        self.cells.rows().encode(w);
        self.brushes.encode(w);
        self.rng.encode(w);
    }

    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Paint {
            phase: Wire::decode(r)?,
            tick: Wire::decode(r)?,
            cells: Board::from_rows(Wire::decode(r)?),
            brushes: Wire::decode(r)?,
            rng: Rng::decode(r)?,
        })
    }
}

/// 1回の変化(ステップかコマンド1つ)の差分: 小さい項目は全部、マスは変わったものだけ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaintDelta {
    /// 局面
    pub phase: Phase,
    /// ティック
    pub tick: u32,
    /// 筆
    pub brushes: [Brush; 2],
    /// 変わったマス(添字と新しい値)
    pub cells: Vec<(u16, Cell)>,
    /// 乱数(`start` で変わる。写しも同じ乱数を持たないと状態が一致しない)
    pub rng: Rng,
}

impl Diff for Paint {
    type Delta = PaintDelta;

    fn diff(old: &Self, new: &Self) -> Option<PaintDelta> {
        if old == new {
            return None;
        }
        let cells = old
            .cells
            .iter()
            .zip(new.cells.iter())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, (_, b))| (i as u16, *b))
            .collect();
        Some(PaintDelta {
            phase: new.phase,
            tick: new.tick,
            brushes: new.brushes,
            cells,
            rng: new.rng,
        })
    }

    fn apply(&mut self, delta: &PaintDelta) {
        self.phase = delta.phase;
        self.tick = delta.tick;
        self.brushes = delta.brushes;
        self.rng = delta.rng;
        for &(i, c) in &delta.cells {
            self.cells[Board::<Cell>::from_index::<Pos>(usize::from(i))] = c;
        }
    }
}
