//! command-queue: 複数人の入力の順序を、到着順ではなくコマンド自身で決める。
//!
//! ネットワークでは、人ごとにコマンドの届く順が違う。到着順に適用すると、人ごとに結果が分かれてしまう。
//! `CommandQueue` は同じティックのコマンドを (プレイヤー番号, プレイヤー内の送信順) の昇順で、
//! そのティックの `step` の前に適用する。届いた順には依存しない。
//!
//! 旗を取り合うゲーム。同じティックに複数人が取りに行くと、番号の小さいプレイヤーが取る。

/// 旗。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Flag {
    /// 持ち主(プレイヤー番号)。だれも取っていなければ `None`
    pub owner: Option<u32>,
    /// 持ち主が変わった回数
    pub changes: u32,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 取った
    Taken { player: u32 },
    /// すでに自分のものだった
    AlreadyYours { player: u32 },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Flag, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 旗を取る。先に適用された人の持ち物になり、あとの人は取れない(取り返す操作は別に作る)。
    #[rule(command)]
    pub fn take(state: Flag, player: u32) -> Outcome {
        match state.owner {
            Some(owner) if owner == player => {
                Outcome::only_event(state, Event::AlreadyYours { player })
            }
            Some(_) => Outcome::unchanged(state),
            None => Outcome::only_event(
                Flag {
                    owner: Some(player),
                    changes: state.changes + 1,
                },
                Event::Taken { player },
            ),
        }
    }

    /// 旗を離す(持ち主だけが離せる)。
    #[rule(command)]
    pub fn release(state: Flag, player: u32) -> Outcome {
        if state.owner == Some(player) {
            Outcome::unchanged(Flag {
                owner: None,
                changes: state.changes + 1,
            })
        } else {
            Outcome::unchanged(state)
        }
    }
}
