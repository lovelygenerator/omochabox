//! door: 状態機械(`cargo omochabox pattern apply state-machine` で生成。生成した後は自由に書き換えてよい)。
//!
//! ルール:
//! - 状態はいつも宣言したもののどれか1つで、始めは `closed`
//! - コマンドごとに、どの状態からどの状態へ移るかを決める。それ以外は状態を変えず `Ignored` で返す
//! - 移ったときは `Moved { from, to }` を出す

/// 状態。
#[derive(Clone, Copy, PartialEq, Eq, Default, omochabox::Arg)]
pub enum State {
    /// closed
    #[default]
    Closed,
    /// open
    Open,
    /// locked
    Locked,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 移った
    Moved {
        /// 前の状態
        from: State,
        /// 後の状態
        to: State,
    },
    /// 効かなかった(状態は変わらない)
    Ignored {
        /// 出したコマンドの名前
        command: &'static str,
        /// そのときの状態
        at: State,
    },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<State, Event>;

fn moved(from: State, to: State) -> Outcome {
    Outcome::only_event(to, Event::Moved { from, to })
}

fn ignored(at: State, command: &'static str) -> Outcome {
    Outcome::only_event(at, Event::Ignored { command, at })
}

/// 遷移の表(コマンドの名前, 前, 後)。テストと図はこの表を読む。
pub const TRANSITIONS: &[(&str, State, State)] = &[
    ("open", State::Closed, State::Open),
    ("close", State::Open, State::Closed),
    ("lock", State::Closed, State::Locked),
    ("unlock", State::Locked, State::Closed),
];

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// open: closed → open
    #[rule(command)]
    pub fn open(state: State) -> Outcome {
        match state {
            State::Closed => moved(state, State::Open),
            _ => ignored(state, "open"),
        }
    }

    /// close: open → closed
    #[rule(command)]
    pub fn close(state: State) -> Outcome {
        match state {
            State::Open => moved(state, State::Closed),
            _ => ignored(state, "close"),
        }
    }

    /// lock: closed → locked
    #[rule(command)]
    pub fn lock(state: State) -> Outcome {
        match state {
            State::Closed => moved(state, State::Locked),
            _ => ignored(state, "lock"),
        }
    }

    /// unlock: locked → closed
    #[rule(command)]
    pub fn unlock(state: State) -> Outcome {
        match state {
            State::Locked => moved(state, State::Closed),
            _ => ignored(state, "unlock"),
        }
    }
}
