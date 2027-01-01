# tips: やりたいこと別の記載例

「こうしたい」から探せる一覧です。各項目は1クレートで、ディレクトリごとコピーして使えます
(依存は `omochabox` と `omochabox-runtime` だけ。runtime をテストでしか使わない項目は `[dev-dependencies]` に置いています。`clippy.toml` も一緒に置いてください)。
各項目の README に、やりたいこと・使う機能・読む順・試し方を書いています。

まず [minimal](minimal)(README の「5分で試す」の題材)を動かしてから、必要な項目を読むのがおすすめです。

## ルールを書く

| やりたいこと | 項目 | 使う機能 |
|---|---|---|
| 最小で動かす | [minimal](minimal) | `#[rules]`、`cli::main`、`Diagram` |
| 数・列挙・空白を含む文字列を引数にしたい | [command-args](command-args) | `FromStr` / `Display`、`format_command` |
| ターン制とリアルタイム(ティック制)を使い分けたい | [turn-vs-tick](turn-vs-tick) | `on_step`、意図を書くコマンド |
| 乱数を使いたい(再現は壊したくない) | [seeded-random](seeded-random) | 状態に持つシード |
| 効かない操作をログに残したい | [ignored-events](ignored-events) | `Ignored` イベント |
| 入力待ち・決着を扱いたい | [status](status) | `#[rule(status)]`、`advance`、`Status::finished(..).attr(..)` |
| 局面によって時間を止めたい | [step-when](step-when) | `#[rule(step_when)]`、`always` |
| ゲームの中の時刻で台本を書きたい | [clock](clock) | `#[rule(clock)]`、`step until clock` |
| 見る人ごとに伏せたい | [roles](roles) | `Visibility`、`Scope`、`#!as` |
| 複数の個体が作用し合う(索敵・同時解決) | [aggregate](aggregate) | 個体のルール、集約のメソッド |

## 確かめる・見る

| やりたいこと | 項目 | 使う機能 |
|---|---|---|
| どんな操作でも崩れない条件を確かめたい | [fuzz](fuzz) | `testing::Fuzz` |
| 挙動を台本とログで確かめたい | [scenario-test](scenario-test) | `.scn`、期待ログ、`BLESS=1` |
| 状態遷移図を自動で作りたい | [diagram](diagram) | `diagram::Diagram` |
| 日本語の文言・機械が読むログにしたい | [narrate](narrate) | `Narrate`、`Format::JsonLines` |
| 決定論をうっかり壊さないようにしたい | [clippy-determinism](clippy-determinism) | `clippy.toml`、`Fuzz` の二度流し |
| 全コマンド・全イベント・全理由・全結果が使われたか確かめたい | [coverage](coverage) | `Coverage`、`staging` |
| 途中の局面から台本を始めたい | [starts](starts) | `Starts`、`#!from` |
| 長いログから細かい出来事を省きたい | [quiet](quiet) | `Narrate::minor`、`#!quiet` |
| 遊び手を書いて結果を数えたい | [policy-tally](policy-tally) | `Policy`、`Fixed`、`Tally` |
| 先読みする遊び手に乱数の未来を見せたくない | [lookahead](lookahead) | `Lookahead`、`Reseed` |

## 保存・規模・通信

| やりたいこと | 項目 | 使う機能 |
|---|---|---|
| 記録して再現したい・途中から再開したい・遅れた入力を巻き戻して取り込みたい | [replay-snapshot](replay-snapshot) | `Recorded`、`replay`、`snapshot`、`Wire`、`sync::Rollback` |
| 数千の単位を速く・軽く扱いたい | [grid-delta](grid-delta) | 一時の格子、`Diff`、`Tracked`・`Replica` |
| 複数人の入力順をそろえたい | [command-queue](command-queue) | `sync::CommandQueue`、`state_hash` |
| 通信で同期したい(途中参加も) | [lockstep](lockstep) | `net::Lockstep`、`Transport` |

## 描画への付け替え

ルールを変えずに表示(CLI → 描画)を付け替える例は、各チュートリアルと [game/rts/skirmish](../game/rts/skirmish) の `view/` にあります。

## 見本の約束

- ルールのファイル(`src/` の `main.rs`・`narration.rs` 以外)は、描画・入力・音・`HashMap`・時刻・ファイルを含みません。
  [misc/purity](../misc/purity) がソースを検査します
- 各項目は小さな題材(旗・扉・綱・ランプ・自動販売機など)を使います。ゲームデザインの良し悪しは見本の対象外です
- 題材ごとのまとまったゲームは [game](../game) にあります
