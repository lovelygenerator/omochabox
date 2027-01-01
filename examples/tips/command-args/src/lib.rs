//! command-args: コマンドの引数に、数・列挙・空白を含む文字列を使う。
//!
//! 引数の型に求めるのは `FromStr`(台本から読む)と `Display`(`format_command` で書き出す)。
//! 両方が対で往復できる(`parse(display(x)) == x`)ようにしておくと、台本・ログ・通信で同じ1行を使える。

/// 書き込みの調子。列挙の引数は `#[derive(omochabox::Arg)]` で `FromStr` と `Display` を対で生成する
/// (名前は列挙子名の snake_case。`#[arg(name = "…")]` で変えられる)。読めなかったときは
/// `omochabox::ParseKeyError`(「何を読もうとして、何が読めなかったか」)を返す。
///
/// 数や座標のように列挙でない独自の型は、`FromStr` と `Display` を手で対に実装する。
#[derive(Clone, Copy, PartialEq, Eq, Default, omochabox::Arg)]
#[arg(what = "モード")]
pub enum Mode {
    /// そのまま書く
    #[default]
    Plain,
    /// 大文字にして書く
    Shout,
}

/// 掲示板。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Board {
    /// 貼られたメモ
    pub notes: Vec<String>,
    /// 今の調子
    pub mode: Mode,
    /// カーソルの位置
    pub cursor: (i32, i32),
}

/// 起きたこと。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// メモを貼った
    Posted { text: String },
    /// 調子を変えた
    ModeChanged(Mode),
    /// カーソルが動いた
    Moved { x: i32, y: i32 },
    /// 全部はがした
    Cleared { count: usize },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Board, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// メモを貼る。引数は `String`(空白を含んでもよい。台本では `"…"` で囲む)。
    #[rule(command)]
    pub fn post(state: Board, text: String) -> Outcome {
        let text = match state.mode {
            Mode::Plain => text,
            Mode::Shout => text.to_uppercase(),
        };
        let mut notes = state.notes;
        notes.push(text.clone());
        Outcome::only_event(Board { notes, ..state }, Event::Posted { text })
    }

    /// 調子を変える。引数は独自の列挙(`Mode`)。
    #[rule(command)]
    pub fn set_mode(state: Board, mode: Mode) -> Outcome {
        Outcome::only_event(Board { mode, ..state }, Event::ModeChanged(mode))
    }

    /// カーソルを動かす。引数は符号つきの整数が2つ。
    #[rule(command)]
    pub fn move_by(state: Board, dx: i32, dy: i32) -> Outcome {
        let cursor = (state.cursor.0 + dx, state.cursor.1 + dy);
        Outcome::only_event(
            Board { cursor, ..state },
            Event::Moved {
                x: cursor.0,
                y: cursor.1,
            },
        )
    }

    /// 全部はがす。引数なしのコマンドは `Command::Clear` と書く。
    #[rule(command)]
    pub fn clear(state: Board) -> Outcome {
        let count = state.notes.len();
        Outcome::only_event(
            Board {
                notes: Vec::new(),
                ..state
            },
            Event::Cleared { count },
        )
    }
}
