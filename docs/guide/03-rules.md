# 3. 状態・コマンド・イベント

[目次](README.md) / 次: [4. 時間の進め方](04-time.md)

ルールは、何を持ち(状態)、何を受け付け(コマンド)、何が起きたと伝えるか(イベント)で決まります。この章では、その3つの宣言のしかたと、受け付けない操作の返し方を説明します。

## 3.1 ルール集合を宣言する

ルールは、インラインの `mod` に `#[omochabox::rules]` を付けて、その中に書きます(proc-macro は別ファイルのモジュールを読めないため)。

```rust
use omochabox::Rng;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Game { /* 状態全体 */ }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event { /* 起きたこと */ }

pub type Outcome = omochabox::Outcome<Game, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn start(state: Game, seed: u64) -> Outcome { /* … */ }

    #[rule(command)]
    pub fn hop(state: Game, dir: Dir) -> Outcome { /* … */ }

    #[rule(on_step, order = 10)]
    pub fn flow(state: Game) -> Outcome { /* … */ }
}
```

マクロが作るもの:

| 生成物 | 中身 |
|---|---|
| `rules::Command` | コマンドの列挙。`Command::Hop { dir }`。引数のないコマンドはユニットの列挙子(`Command::Rest`) |
| `rules::Rules` | `omochabox::RuleSet` の実装。コマンドを当てる `Rules::handle(state, command)` と、1ステップ進める `Rules::step(state)` など |

呼ぶ側は `use omochabox::RuleSet;` を書きます。生成物は手で書き換えません。

## 3.2 ルールの形

- 第1引数は状態を**値で**受け取ります(参照・`self`・ジェネリクス・async は使えません)
- 追加の引数は `名前: 型` の値渡しです。台本の1行の語になります
- 戻り値は `Outcome { state, events }`。新しい状態と、起きたことの列です

```rust
Outcome::only_event(state, Event::Hopped { to })   // イベント1つ
Outcome::unchanged(state)                          // 何も起きない
Outcome { state, events }                          // 複数のイベント
```

## 3.3 イベント

- 「何が起きたか」だけを書きます(跳んだ・死んだ・落札した)。表示の文言・効果音の判断は表示の側です
- 表示の文言は、別の型に `Narrate` を実装して書きます(第1回)。`match` に `_` を使わなければ、イベントを足したときに文言の書き忘れがコンパイルエラーになります
- 文言を書く前は、`DebugText<Rules>`(`Debug` 表記のまま出す表示)を登録すれば動かせます

## 3.4 引数の型と台本の表記

| 引数 | 書き方 | 台本 |
|---|---|---|
| 数・文字列 | `u64`・`u32`・`String` など | `start 7` / `say "こんにちは 村長"` |
| 列挙 | `#[derive(omochabox::Arg)]` | `hop up`(別名 `#[arg(alias = "u")]` で `hop u`) |
| 接頭辞つきの番号 | 整数を1つ持つタプル構造体に `#[derive(omochabox::Arg)]` と `#[arg(prefix = "p", offset = 1, max = 2)]` | `play p1 5` |
| 役割 | 列挙子 `Spectator` / `Seat(Seat)` に `#[derive(omochabox::Arg)]` | `--as p1` / `#!as spectator` |
| 自分の型 | `Display` と `FromStr` を対で書く | 数だけの番号など(第2回の `Card`) |

- `derive(Arg)` は `FromStr`・`Display`・`Debug`(どれも台本の表記)・`ALL`・`arg_name()` を作ります。`derive(Debug)` は一緒に付けません
- 名前の既定は snake_case。変えるときは `#[arg(name = "…")]`
- 空白を含む文字列は `"…"` で囲みます(`\"` と `\\` でエスケープ)
- `Fuzz` は生成したコマンドが台本の1行と往復できるかを既定で確かめます。`Display` と `FromStr` が食い違うと見つかります

## 3.5 受け付けない操作は `Ignored` で返す

```rust
#[derive(Clone, Copy, PartialEq, Eq, omochabox::Arg)]
pub enum Ignore {
    NotStarted,
    AlreadyStarted,
    Finished,
    Edge,
}

#[rule(command)]
pub fn hop(mut state: Crossing, dir: Dir) -> Outcome {
    if let Some(reason) = state.not_playing() {
        return Outcome::only_event(state, Event::Ignored { reason });
    }
    // …
}
```

- 黙って捨てると、ログに残らず、テストでも気づけません
- 理由の列挙は `derive(Arg)` にします。全部の理由が一度は出たかを、`Coverage::assert_labels_each(Ignore::ALL, …)` で確かめられます
- 受け付けるかの検査はゲーム側の公開関数にし、ルールと遊び手が同じ関数を使います
- 決着の後など、**全部のコマンドに共通の判定**は `#[rule(guard)]` に1つだけ書きます。各コマンドの先頭に同じ `if` を書きません

```rust
/// 決着の後は、どのコマンド(仕込みも)も無視する
#[rule(guard)]
pub fn guard(state: &Crossing, command: &Command) -> Option<Event> {
    match command {
        Command::Restart => None, // 決着の後でも受け付けるコマンドは通す
        _ if state.is_over() => Some(Event::Ignored { reason: Ignore::Finished }),
        _ => None,
    }
}
```

- `Rules::handle` が全部のコマンドの前に呼び、`Some(イベント)` なら状態を変えずにそのイベント1つを返します。`Fuzz`・台本・ランタイムのどこから呼んでも同じです(ルール関数を直接呼ぶテストでは通りません)
- コマンドごとの局面の違い(戦闘中だけ・店の中だけ)も `match command` で書けますが、判定がコマンドの中身に近いなら各ルールに残すほうが読みやすいこともあります
- 1コマンドの中で数えた値(きっかけの連鎖の数など)をテストで確かめたいときは、そのコマンドだけ戻り値を `Traced` にして診断値を添えます。診断値は状態にもイベントにも載らず、テスト(`Fuzz::check_diag`・`Driver::last_diag`)だけが受け取ります

```rust
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Diag {
    pub triggers: u8, // このコマンドで処理したきっかけの数
}
pub type Traced = omochabox::Traced<Fight, Event, Diag>;

#[rule(command)]
pub fn play(state: Fight, card: Slot) -> Traced {
    let (outcome, triggers) = resolve(state, card);
    Traced::new(outcome, Diag { triggers })
}
// テスト: Fuzz::<Rules>::new().check_diag(|d| if d.triggers < 64 { Ok(()) } else { Err("…".into()) })
```

- イベントで分かる値(段の番号がイベントの `wave` に載っているなど)は、診断値にせずイベントから数えます

## 3.6 仕込みのコマンド

台本やテストで局面を作るためだけのコマンドには `staging` を付けます。

```rust
/// 単独で戦闘を始める(局面づくり用)
#[rule(command, staging)]
pub fn begin(state: Battle, foe: Foe, hp: u16, potions: u8, sword: bool, seed: u64) -> Outcome { /* … */ }
```

- 生成漏れの検査(`Fuzz`)と網羅(`Coverage::assert_all_commands`)から外れます
- `--commands` では別の見出しに出ます
- 役割から見たログでは、仕込みの行も、仕込みから出たイベントも審判だけに見えます。仕込みで戦闘を始めると、`#!as player` の台本では戦闘が始まった出来事も消えます

途中の局面から台本を始めたいだけなら、仕込みのコマンドより開始局面(`Starts` と `#!from`)が向いています([第4回](02-4-errand.md))。開始局面からの台本は、役割から見たログでも始めから全部の出来事が見えます。仕込みを使う台本は審判の視点で書きます

## 3.7 1つの状態に1つのルール集合

ルール集合は「1つの状態に対するルールの集まり」です。シーンを別のルール集合にして入れ子にすることもできます(親のルールから `child::rules::Rules::handle` で委譲する)。分け方の基準は [14.6](14-design.md#146-シーンをどこで分けるか)。

## やりたいこと別の見本

- コマンドの引数: `examples/tips/command-args`
- 受け付けない操作: `examples/tips/ignored-events`
- 文言: `examples/tips/narrate`
- 個体のルールと集約: `examples/tips/aggregate`

## 次へ

[4. 時間の進め方](04-time.md)では、コマンドとイベントを、時間の流れにどう乗せるかを説明します。
