//! 不変条件テストの補助。
//!
//! 「固定シードのランダムな操作列(コマンドと毎ステップのルール)を流し、操作のたびに
//! 不変条件 `check` が崩れないこと」を数行で書けるようにする。
//!
//! ```ignore
//! use omochabox_runtime::testing::Fuzz;
//!
//! #[test]
//! fn ランダムな操作列でも不変条件が守られる() {
//!     Fuzz::<rules::Rules>::new()
//!         .seeds(1..=300)
//!         .steps(400)
//!         .command(|rng, state| random_command(rng, state))
//!         .check(check)   // fn(&before, &after, &events) -> Result<(), String>
//!         .run();
//! }
//! ```
//!
//! - 乱数は外部クレートを使わない xorshift。シードが同じなら必ず同じ操作列になる
//! - 不変条件が崩れたら、シード・何手目か・操作・直前の状態・それまでの履歴を出して失敗する。
//!   崩れた操作までの操作列を最小化した再現手順(台本の形)も添える([`Fuzz::shrink`])
//! - 毎ステップのルールは既定で1つごとに確かめる。ステップ全体の後に1回だけ確かめたいときは
//!   `check_each_rule(false)`
//! - `COMMANDS` のうち一度も生成されなかったコマンドがあれば失敗する(生成関数への足し忘れを検出)。
//!   仕込みのコマンド(`#[rule(command, staging)]`)は対象外
//!   始めの局面から出せないコマンドは `uncovered(["start"])` で外す
//! - 直前の操作(コマンド・ルール1つ・ステップ全体)で不変条件を変えるときは `check_op`([`Op`])
//! - 各シードを2回実行し、操作列・イベント・最後の状態(`Debug` 表記)が一致しなければ失敗する
//!   (決定論の確認。`HashMap`/`HashSet` の反復順・時刻・外部の乱数などを使うと崩れる)。
//!   そのため `command` の生成関数は、渡された乱数と状態だけから作ること。`determinism(false)` で止められる
//! - 遊び手(`policy`)や複数の `Fuzz`・台本の集まりで全コマンド・イベントの種類が出たかは [`Coverage`] で確かめる
//! - 条件を満たすシードを探す: [`Fuzz::find`]。遊び手の操作列を台本にする: [`FuzzRun::scenario`](開始のコマンドは [`Fixed::then`])。
//! - 状態を複製して先を試す遊び手は [`Lookahead`] で書く。ルール集合が `omochabox::Reseed` を実装していれば、
//!   [`Lookahead::reseeded`] で乱数の未来を見ずに試せる
//! - 手書きのテストでコマンド・ステップを1つずつ当てる(不変条件つき): [`Driver`]
//! - 遊び手の実行の結果・属性の分布を数える: [`Tally`]
//! - コマンドの使われ方・無効操作の割合([`Fuzz::ignored`])・有効手の数([`Fuzz::options`])を数える: [`Choices`]
//! - 2つの陣営の遊び手を総当たりで戦わせ、勝率の表・陣営の偏り・支配される戦略・三すくみを出す: [`Matchup`]
//! - 3人以上の卓で席ごとに作戦を割り当てて流し、作戦ごとの1位率・平均順位・席順の偏り・2人ずつの比べを出す: [`Seating`]
//! - 途中の優勢度を記録し([`Fuzz::trace`])、逆転回数・接戦の割合などを数える: [`Swing`] / [`Tally::swings`]
//! - 到達した状態を記録し([`Fuzz::reach`])、異なる状態の数・実行を足すごとの増え方を数える: [`Reach`]
//! - 役割ごとの遊び手([`RolePolicy`])に、その役割から見た状態と見えたイベントだけを渡して遊ばせる: [`Seats`]
//!   (ルール集合が `omochabox::Observe` を実装しているとき)
//! - コマンドが1行の書式で往復できるか: `Fuzz` が既定で確かめる。手で確かめるなら [`assert_round_trip`]
mod choices;
mod coverage;
mod driver;
mod fuzz;
mod matchup;
mod parallel;
mod policy;
mod reach;
mod rng;
mod seating;
mod seats;
mod snapshot;
mod swing;
mod tally;
#[cfg(test)]
mod tests;

pub use choices::{Choices, Usage};
pub use coverage::{event_kind, Coverage};
pub use driver::Driver;
pub use fuzz::{assert_round_trip, Fuzz, FuzzRun, Op};
pub use matchup::{Matchup, Record, Side};
pub use parallel::parallel;
pub use policy::{Fixed, Lookahead, Policy, Then};
pub use reach::Reach;
pub use rng::Rng;
pub use seating::{Placing, Seating};
pub use seats::{seen_by, RolePolicy, Seats};
pub use snapshot::{assert_snapshots, scenario_paths};
pub use swing::Swing;
pub use tally::{Stats, Tally, UNFINISHED};
