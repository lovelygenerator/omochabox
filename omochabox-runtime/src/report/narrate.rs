//! 表示のトレイト(`Narrate` / `NarrateAs`)と、既定の表示 `DebugText`。

use omochabox::{RuleSet, Visibility};

/// ルール集合の表示(ルールの外に置く。ルールのクレートには持ち込まない)。
///
/// 表示を書くクレートで型を1つ作り、それに実装する(ルール集合の型 `Rules` は別クレートにあるので、
/// そちらに直接は実装できない)。
///
/// ```ignore
/// pub struct GameText;
/// impl Narrate for GameText {
///     type Rules = my_game::rules::Rules;
///     const STEP: &'static str = "ターン";
///     fn event(event: &my_game::Event) -> String { ... }
///     fn state(state: &my_game::State) -> Vec<String> { ... }
/// }
/// ```
pub trait Narrate {
    /// 表示するルール集合
    type Rules: RuleSet;
    /// ステップの呼び名(「ターン」「t」など)
    const STEP: &'static str;
    /// イベント1件を表示する文言にする
    fn event(event: &EventOf<Self>) -> String;
    /// 状態を表示する文言(複数行)にする
    fn state(state: &StateOf<Self>) -> Vec<String>;

    /// イベントを、それが起きた直後の状態と一緒に表示する文言にする。既定は [`Narrate::event`]。
    ///
    /// 表示のための文脈(今の面の番号から台詞を引く、など)が状態にあるときに上書きする。
    /// イベントを表示のために太らせずに済む。状態は、そのコマンド・ステップを適用した**後**の状態。
    fn event_in(event: &EventOf<Self>, state: &StateOf<Self>) -> String {
        let _ = state;
        Self::event(event)
    }

    /// 細かい出来事か。既定は `false`(どれも細かくない)。
    ///
    /// 台本の先頭に `#!quiet` を書くと、真を返したイベントをログ(text・brief・jsonl)から省く。
    /// 毎ステップ起きて筋に関わらないもの(雑魚の移動・経験値・時間の経過など)を真にして、
    /// 長い台本の期待ログを人が読める長さにする。省いた結果、何も残らないステップは見出しも出ない。
    /// 状態は [`Narrate::event_in`] と同じく、そのコマンド・ステップを適用した**後**の状態。
    /// 網羅の集計(`Coverage`)と `Fuzz` は省かずに数える。
    fn minor(event: &EventOf<Self>, state: &StateOf<Self>) -> bool {
        let _ = (event, state);
        false
    }
}

/// 名前から開始局面を作る関数(`Starts::start`。`Coverage::starts` が持つ)。
pub type StartFn<S> = fn(&str) -> Option<S>;

/// 名前つきの開始局面。台本の先頭の `#!from 名前` と CLI の `--from 名前` で選ぶ。
///
/// 表示の型(`Narrate` を実装した型。runtime を使ってよい側)に実装し、`Entry::starts` / `Coverage::starts` で登録する。
/// 局面はゲーム側の関数で作る(遊び手で進めた局面、仕込みのコマンドを並べた局面など)。
/// 同じ名前からは毎回同じ局面を作ること(期待ログを固定するため)。
///
/// ```ignore
/// impl Starts for ErrandText {
///     const STARTS: &'static [&'static str] = &["forest"];
///     fn start(name: &str) -> Option<Errand> {
///         match name {
///             "forest" => Some(in_forest()),
///             _ => None,
///         }
///     }
/// }
/// ```
pub trait Starts: Narrate {
    /// 開始局面の名前の一覧(`--commands` とエラーの案内に出す)
    const STARTS: &'static [&'static str];
    /// 名前から開始局面を作る。知らない名前は `None`
    fn start(name: &str) -> Option<StateOf<Self>>;
}

/// 表示文言を書かなくても使える既定の表示。イベントと状態を `Debug` の表記で出す。
///
/// まず動かして確かめたいときに使い、文言が欲しくなったら自分の型に `Narrate` を実装して差し替える。
///
/// ```ignore
/// cli::main(&[cli::Entry::new::<DebugText<my_game::rules::Rules>>("my_game")])
/// ```
pub struct DebugText<R>(std::marker::PhantomData<fn() -> R>);

impl<R: RuleSet> Narrate for DebugText<R>
where
    R::State: std::fmt::Debug,
    R::Event: std::fmt::Debug,
{
    type Rules = R;
    const STEP: &'static str = "step";

    fn event(event: &R::Event) -> String {
        format!("{event:?}")
    }

    fn state(state: &R::State) -> Vec<String> {
        vec![format!("{state:?}")]
    }
}

/// 表示 `N` が扱うルール集合のイベントの型。
pub type EventOf<N> = <<N as Narrate>::Rules as RuleSet>::Event;
/// 表示 `N` が扱うルール集合の状態の型。
pub type StateOf<N> = <<N as Narrate>::Rules as RuleSet>::State;
/// 表示 `N` のルール集合のコマンドの型
pub type CommandOf<N> = <<N as Narrate>::Rules as RuleSet>::Command;
/// 表示 `N` のルール集合の役割の型(`Visibility`)
pub type RoleOf<N> = <<N as Narrate>::Rules as Visibility>::Role;

/// 役割ごとの状態の表示(台本の `show` を役割から見たとき)。ルール集合が [`Visibility`] を実装し、
/// CLI の `--as` で役割を選べるようにするとき(`Entry::with_roles`)に、表示の型に実装する。
///
/// 既定の実装は持たない(既定で [`Narrate::state`] を返すと、役割から見えない値が `show` に出るため)。
/// 審判の `show` は今までどおり [`Narrate::state`]。
pub trait NarrateAs: Narrate
where
    Self::Rules: Visibility,
{
    /// 役割 `role` から見た状態を表示する文言(複数行)にする。
    fn state_as(state: &StateOf<Self>, role: &RoleOf<Self>) -> Vec<String>;
}
