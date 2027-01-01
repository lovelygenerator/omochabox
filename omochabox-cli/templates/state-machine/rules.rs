//! {{name}}: 状態機械(`cargo omochabox pattern apply state-machine` で生成。生成した後は自由に書き換えてよい)。
//!
//! ルール:
//! - 状態はいつも宣言したもののどれか1つで、始めは `{{initial}}`
//! - コマンドごとに、どの状態からどの状態へ移るかを決める。それ以外は状態を変えず `Ignored` で返す
//! - 移ったときは `Moved { from, to }` を出す

/// 状態。
#[derive(Clone, Copy, PartialEq, Eq, Default, omochabox::Arg)]
pub enum State {
{{variants}}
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
{{table}}
];

#[omochabox::rules]
pub mod rules {
    use super::*;
{{commands}}
}
