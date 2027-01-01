//! 実行ログ(人間向けテキスト / AI・ツール向け JSON Lines)。
//! 表示用の日本語は、ルール集合ごとの `Narrate` 実装(見本では各題材の `narration.rs`)に置く。//!
//! 中身はファイルに分けているが、公開するパスは `omochabox_runtime::report::…` のまま。
//! - `narrate`: 表示のトレイト(`Narrate` / `NarrateAs`)と既定の表示
//! - `record`: ログのレコード(台本の実行と出力の間の形)
//! - `exec`: 台本を実行してレコードにする
//! - `render`: レコードを整形ログ・jsonl にする

use omochabox::Visibility;

use crate::runtime::Runtime;
use crate::scenario::ScenarioError;

mod exec;
mod narrate;
mod record;
mod render;

use exec::run_inner;
pub(crate) use exec::Lens;
pub use narrate::{
    CommandOf, DebugText, EventOf, Narrate, NarrateAs, RoleOf, StartFn, Starts, StateOf,
};
pub(crate) use render::json_str;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
/// ログの出力形式
pub enum Format {
    /// 人が読む整形ログ
    Text,
    /// AI などが機械的に読む JSON Lines(1行1レコード)
    JsonLines,
    /// 整形ログから、(見せる)イベントを出さなかった操作の行を省いたもの。
    /// 遊び手の操作列を書き出した長い台本の期待ログ用。`show` の行と決着は省かない
    Brief,
}

/// シナリオを、与えたランタイムで実行してログにする。ランタイムは差し替えられる。
///
/// ルール集合が `#[rule(status)]` を宣言していれば、進行の状態(入力待ち・決着)を使う:
/// - 台本の `advance` / `step until finished` で、入力待ちか決着まで進められる
///   (宣言していなければ、これらの行は読み込みのときにエラー)
/// - 決着したら、ログに結果を1度だけ出す(`finished`)。決着の後の `step` と `@T` の早送りは何もしない
///   (コマンドは決着の後も適用する)
///
/// `#[rule(clock)]` を宣言していれば、ログの見出しはゲームの時刻になる。
///
/// # Errors
///
/// 台本を読めない(書式の誤り・知らないコマンド・引数の誤り・登録にない開始局面など)か、
/// 上限つきの進め(`step until … max N`)が上限を超えたとき。エラーは行番号つき。
pub fn run<N: Narrate, B: Runtime<N::Rules>>(
    source: &str,
    runtime: B,
    format: Format,
) -> Result<String, ScenarioError>
where
    EventOf<N>: std::fmt::Debug,
{
    run_inner::<N, B>(source, runtime, format, None)
}

/// `run` を、役割 `role`(`None` は審判)から見たログにする。
///
/// イベントとコマンドは `Visibility::event_scope` / `command_scope` に従って伏せ、`show` は
/// `NarrateAs::state_as` で出す。決着の行(`finished`)は全員に出る。
///
/// # Errors
///
/// 台本を読めない(書式の誤り・知らないコマンド・引数の誤り・登録にない開始局面など)か、
/// 上限つきの進め(`step until … max N`)が上限を超えたとき。エラーは行番号つき。
pub fn run_as<N: NarrateAs, B: Runtime<N::Rules>>(
    source: &str,
    runtime: B,
    format: Format,
    role: Option<&RoleOf<N>>,
) -> Result<String, ScenarioError>
where
    N::Rules: Visibility,
    EventOf<N>: std::fmt::Debug,
{
    let Some(role) = role else {
        return run::<N, B>(source, runtime, format);
    };
    let event = |e: &EventOf<N>| <N::Rules as Visibility>::event_scope(e).seen_by(Some(role));
    let command = |c: &CommandOf<N>| <N::Rules as Visibility>::command_scope(c).seen_by(Some(role));
    let state = |s: &StateOf<N>| N::state_as(s, role);
    let lens = Lens::<N> {
        event: &event,
        command: &command,
        state: &state,
    };
    run_inner::<N, B>(source, runtime, format, Some(&lens))
}
