//! roles: 見る人ごとに伏せる(`Visibility`・`Scope`・`#!as`)。
//!
//! 題材は数当て。隠す人(`hider`)が 1〜9 の数を伏せて決め、当てる人(`guesser`)が1回だけ当てる。
//! 隠した数は、開くまで隠す人(と審判)にしか見えない。
//!
//! - 誰に何が見えるかはルールなので、ルール集合の型に `omochabox::Visibility` を実装する
//! - 伏せる値はイベントの型で表す(`Hidden { number: None }`)
//! - 引数の数を伏せられないので、`hide` の行は行ごと隠す人だけ(`command_scope`)
//! - 見え方は `view(state, Option<Role>)` の1つの関数にまとめ、`show` と遊び手が使う(`None` は審判)

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod narration;
pub use narration::ENTRIES;

/// 役割(審判は入れない)。名前は `spectator` / `hider` / `guesser`。
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
#[arg(what = "役割")]
pub enum Role {
    /// 観戦者
    Spectator,
    /// 隠す人
    Hider,
    /// 当てる人
    Guesser,
}

/// 状態全体。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Game {
    /// 隠した数
    pub hidden: Option<u8>,
    /// 当てようとした数
    pub guess: Option<u8>,
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 数を隠した(隠す人以外には `number: None`)
    Hidden { number: Option<u8> },
    /// 当てようとした
    Guessed { number: u8 },
    /// 開いた
    Revealed { number: u8, hit: bool },
    /// 効かなかった(出した人だけに見える)
    Ignored { by: Role },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Game, Event>;

fn ignored(state: Game, by: Role) -> Outcome {
    Outcome::only_event(state, Event::Ignored { by })
}

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 隠す人が数を隠す。
    #[rule(command)]
    pub fn hide(mut state: Game, number: u8) -> Outcome {
        if state.hidden.is_some() || !(1..=9).contains(&number) {
            return ignored(state, Role::Hider);
        }
        state.hidden = Some(number);
        Outcome::only_event(
            state,
            Event::Hidden {
                number: Some(number),
            },
        )
    }

    /// 当てる人が当てる。開くのもここ(1回で決着)。
    #[rule(command)]
    pub fn guess(mut state: Game, number: u8) -> Outcome {
        let Some(hidden) = state.hidden else {
            return ignored(state, Role::Guesser);
        };
        if state.guess.is_some() {
            return ignored(state, Role::Guesser);
        }
        state.guess = Some(number);
        Outcome {
            state,
            events: vec![
                Event::Guessed { number },
                Event::Revealed {
                    number: hidden,
                    hit: hidden == number,
                },
            ],
        }
    }

    /// 待っている役割の名前を外周に伝える。
    #[rule(status)]
    pub fn status(state: &Game) -> omochabox::Status {
        match (state.hidden, state.guess) {
            (None, _) => omochabox::Status::awaiting_from(["hider"]),
            (Some(_), None) => omochabox::Status::awaiting_from(["guesser"]),
            (Some(h), Some(g)) if h == g => omochabox::Status::finished("hit"),
            (Some(_), Some(_)) => omochabox::Status::finished("miss"),
        }
    }
}

/// 誰に何が見えるか。`_` なしの match で、イベントを足すとここがコンパイルエラーになる。
impl omochabox::Visibility for rules::Rules {
    type Role = Role;

    fn roles(_: &Game) -> Vec<Role> {
        vec![Role::Spectator, Role::Hider, Role::Guesser]
    }

    fn event_scope(event: &Event) -> omochabox::Scope<Role, Event> {
        use omochabox::Scope;
        match event {
            // 隠した数は隠す人だけ。ほかには「隠した」ことだけ
            Event::Hidden { .. } => Scope::Redacted {
                full: vec![Role::Hider],
                others: Event::Hidden { number: None },
            },
            // 無効な操作は出した人だけ
            Event::Ignored { by } => Scope::Only(vec![*by]),
            Event::Guessed { .. } | Event::Revealed { .. } => Scope::All,
        }
    }

    fn command_scope(command: &rules::Command) -> omochabox::Scope<Role, rules::Command> {
        match command {
            // 引数だけは伏せられないので、行ごと隠す人だけ
            rules::Command::Hide { .. } => omochabox::Scope::Only(vec![Role::Hider]),
            rules::Command::Guess { .. } => omochabox::Scope::All,
        }
    }
}

/// ある役割から見た状態。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct View {
    /// 隠したか
    pub hidden: bool,
    /// 隠した数(見える人だけ。開いた後は全員)
    pub number: Option<u8>,
    /// 当てようとした数
    pub guess: Option<u8>,
}

/// 役割 `role` から見た状態(`None` は審判)。
pub fn view(state: &Game, role: Option<Role>) -> View {
    let sees = matches!(role, None | Some(Role::Hider)) || state.guess.is_some();
    View {
        hidden: state.hidden.is_some(),
        number: state.hidden.filter(|_| sees),
        guess: state.guess,
    }
}
