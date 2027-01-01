//! ignored-events: 局面に合わない操作は、黙って無視せず `Ignored` のイベントで返す。
//!
//! 「状態が変わらなかった」だけでは、台本のログには何も出ない。
//! 無視したことをイベントで残せば、台本のログ(や `Fuzz`)で「効かなかった操作」に気づける。

/// 扉の状態。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Door {
    /// 閉まっている(鍵はかかっていない)
    #[default]
    Closed,
    /// 開いている
    Open,
    /// 鍵がかかっている
    Locked,
}

/// 効かなかった理由。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    /// もうその状態だった
    AlreadyThere,
    /// 鍵がかかっている
    LockedShut,
    /// 開いたままでは鍵をかけられない
    StillOpen,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 開いた
    Opened,
    /// 閉まった
    Closed,
    /// 鍵をかけた
    Locked,
    /// 鍵を外した
    Unlocked,
    /// 効かなかった(状態は変わらない)
    Ignored { reason: Reason },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Door, Event>;

fn ignored(door: Door, reason: Reason) -> Outcome {
    Outcome::only_event(door, Event::Ignored { reason })
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 開ける。
    #[rule(command)]
    pub fn open(state: Door) -> Outcome {
        match state {
            Door::Closed => Outcome::only_event(Door::Open, Event::Opened),
            Door::Open => ignored(state, Reason::AlreadyThere),
            Door::Locked => ignored(state, Reason::LockedShut),
        }
    }

    /// 閉める。
    #[rule(command)]
    pub fn close(state: Door) -> Outcome {
        match state {
            Door::Open => Outcome::only_event(Door::Closed, Event::Closed),
            Door::Closed | Door::Locked => ignored(state, Reason::AlreadyThere),
        }
    }

    /// 鍵をかける。
    #[rule(command)]
    pub fn lock(state: Door) -> Outcome {
        match state {
            Door::Closed => Outcome::only_event(Door::Locked, Event::Locked),
            Door::Open => ignored(state, Reason::StillOpen),
            Door::Locked => ignored(state, Reason::AlreadyThere),
        }
    }

    /// 鍵を外す。
    #[rule(command)]
    pub fn unlock(state: Door) -> Outcome {
        match state {
            Door::Locked => Outcome::only_event(Door::Closed, Event::Unlocked),
            Door::Open | Door::Closed => ignored(state, Reason::AlreadyThere),
        }
    }
}
