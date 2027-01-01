//! step-when: 局面によって時間を止める(`#[rule(step_when)]`・`always`)。
//!
//! 題材は信号機。青 → 黄 → 赤 → 青 … と時間で変わる。止める(`pause`)と信号は変わらなくなり、
//! 動かす(`resume`)と続きから変わる。壁の時計(`wall`)だけは止めていても進む。
//!
//! 「止まっている間は何もしない」を、ステップのルールごとに `if` で書かない。
//! `#[rule(step_when)]` に条件を1つだけ書くと、偽の間は `on_step` のルールが状態を変えずイベントも出さない。
//! 条件によらず動かしたいルールは `#[rule(on_step, order = N, always)]` にする。

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

/// 信号の色。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Light {
    /// 青
    #[default]
    Green,
    /// 黄
    Yellow,
    /// 赤
    Red,
}

impl Light {
    /// その色が続くステップ数。
    pub fn length(self) -> u32 {
        match self {
            Light::Green => 4,
            Light::Yellow => 1,
            Light::Red => 3,
        }
    }

    /// 次の色。
    pub fn next(self) -> Light {
        match self {
            Light::Green => Light::Yellow,
            Light::Yellow => Light::Red,
            Light::Red => Light::Green,
        }
    }
}

/// 状態全体。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Signal {
    /// 止めているか
    pub paused: bool,
    /// 今の色
    pub light: Light,
    /// 今の色になってからのステップ数
    pub elapsed: u32,
    /// 壁の時計(止めていても進む)
    pub wall: u32,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 止めた
    Paused,
    /// 動かした
    Resumed,
    /// 色が変わった
    Changed { light: Light },
    /// 効かなかった
    Ignored,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Signal, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 止める。
    #[rule(command)]
    pub fn pause(mut state: Signal) -> Outcome {
        if state.paused {
            return Outcome::only_event(state, Event::Ignored);
        }
        state.paused = true;
        Outcome::only_event(state, Event::Paused)
    }

    /// 動かす。
    #[rule(command)]
    pub fn resume(mut state: Signal) -> Outcome {
        if !state.paused {
            return Outcome::only_event(state, Event::Ignored);
        }
        state.paused = false;
        Outcome::only_event(state, Event::Resumed)
    }

    /// 壁の時計。`always` なので `step_when` によらず毎ステップ動く。
    #[rule(on_step, order = 0, always)]
    pub fn wall(mut state: Signal) -> Outcome {
        state.wall += 1;
        Outcome::unchanged(state)
    }

    /// 信号が変わる。止めている間は `step_when` が偽なので動かない(ここに `if paused` を書かない)。
    #[rule(on_step, order = 10)]
    pub fn cycle(mut state: Signal) -> Outcome {
        state.elapsed += 1;
        if state.elapsed < state.light.length() {
            return Outcome::unchanged(state);
        }
        state.light = state.light.next();
        state.elapsed = 0;
        let light = state.light;
        Outcome::only_event(state, Event::Changed { light })
    }

    /// 動かしている間だけ時間が進む(`always` のルールを除く)。
    #[rule(step_when)]
    pub fn step_when(state: &Signal) -> bool {
        !state.paused
    }
}
