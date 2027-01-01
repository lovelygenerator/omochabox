//! diagram: ルールから状態遷移図(Mermaid)を自動で作る。
//!
//! ルールは純粋関数なので、初期状態から「与えるコマンド」を総当たりして、到達できる状態と遷移を機械的に列挙できる。
//! 図は文書ではなくテストの期待値にして、ルールを変えたら図も変わる(古くならない)ようにする。

/// 回転ゲートの状態。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Gate {
    /// 閉じている(押しても回らない)
    #[default]
    Locked,
    /// 開いている(押すと1人通れて閉じる)
    Unlocked,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 開いた
    Unlocked,
    /// 1人通って閉じた
    Passed,
    /// 閉じているので回らなかった
    Blocked,
    /// すでに開いているのでコインは戻った
    Refunded,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Gate, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// コインを入れる。
    #[rule(command)]
    pub fn coin(state: Gate) -> Outcome {
        match state {
            Gate::Locked => Outcome::only_event(Gate::Unlocked, Event::Unlocked),
            Gate::Unlocked => Outcome::only_event(state, Event::Refunded),
        }
    }

    /// バーを押す。
    #[rule(command)]
    pub fn push(state: Gate) -> Outcome {
        match state {
            Gate::Unlocked => Outcome::only_event(Gate::Locked, Event::Passed),
            Gate::Locked => Outcome::only_event(state, Event::Blocked),
        }
    }
}
