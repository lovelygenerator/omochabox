# omochabox(おもちゃ箱)

**面白さは、ルールにある。** ゲームのルール(メカニクス)だけを純粋関数で書き、
画面がなくても動かせて、テストできて、再現できるようにする Rust のフレームワークです。

**▶ [ブラウザで試す(playground)](https://lovelygenerator.github.io/omochabox/)** — 何も入れずに、見本のゲーム8本を遊び、台本を書き換えてログを読めます。かえるの川わたりと「5分で試す」の爆弾は、ルールもその場で書き換えられます。「新しく作る」では、コマンドや出来事を自分で宣言して、ルールを一から作れます。

> **English**: *The fun is in the rules.* omochabox is a Rust framework for writing game mechanics as pure functions,
> separate from rendering, input, audio and assets. Try the eight sample games in your browser in the
> [playground](https://lovelygenerator.github.io/omochabox/) (UI in Japanese). You declare rules with `#[rules]`; the framework builds the rest —
> applying commands, advancing turns or ticks, running scenario scripts, a CLI, logs for people (text) and for AI or tools
> (JSON Lines), invariant fuzzing, playtesting bots with metrics (win rates, comebacks, choice width), and lockstep networking. Rules are deterministic, so a recorded
> command list replays exactly. The runtime is swappable, so the same rules run in a CLI, in Macroquad, or behind a Bevy
> or Godot bridge. Documentation is written in Japanese; an English summary of the guide is in
> [docs/guide/en.md](docs/guide/en.md), and the crate-level rustdoc has an English summary.

- **ルールだけを書く**: 描画・入力・音・アセットを一切含まないルールを `#[rules]` で宣言する
- **外周は自動で組まれる**: コマンドの適用、ステップ(ターン/ティック)の進行、台本の実行、CLI、ログ
- **テキストで確かめてから描く**: 台本を流して整形ログ(人間向け)や JSON Lines(AI向け)で挙動を確認し、スナップショット・不変条件テストで固める
- **遊びを測る**: 遊び手を多数のシードで流し、勝率の偏り・逆転と接戦・選択の幅・到達した状態の数を数える(何を良いと見なすかは使う人が決める)
- **決定論**: 同じコマンド列なら必ず同じ結果。コマンドを記録すればリプレイできる
- **ランタイムは差し替え可能**: ルールの実行と状態の保存は `Runtime`(アダプタ)。描画エンジンや ECS へのブリッジもここに足す

> 状態: 0.x(開発初期)。0.x の間は minor を上げる版で API が変わりえます。
> 最低サポートの Rust は 1.75(公開する5クレートのみ。`examples/` は対象外)。

| クレート | 役割 |
|---|---|
| `omochabox` | コア。`Outcome`・`RuleSet`・`#[rules]`。ルールのクレートはこれだけに依存する |
| `omochabox-macros` | `#[rules]` の実装(`omochabox` 経由で使う) |
| `omochabox-runtime` | ルールの実行と状態の保存(`Runtime`)、台本・ログ・CLI・テスト補助・通信 |
| `omochabox-kit` | ルールで使い回す部品(格子 `Grid`・乱数の流れ・予定表)。依存はコアだけ。使わなくてもよい |
| `omochabox-cli` | メカニクスのカタログ(`cargo omochabox`)。ルールの文と用語の表・検索・足場の生成・文書への用語リンク。依存なし |

ほかに、次の連携をリポジトリに置いています(crates.io には出していません。必要な Rust は本体より新しく、1.94〜1.95 以上です)。

| 連携 | 役割 |
|---|---|
| [`omochabox-bevy`](omochabox-bevy) | ルールを Bevy の中で動かすブリッジ |
| [`omochabox-godot`](omochabox-godot) | ルールを Godot の中で動かすブリッジ(GDExtension。画面は GDScript。確認は Linux だけ) |
| [`omochabox-yomi`](omochabox-yomi) | ルールの中身をスクリプト言語 yomi で書く連携(試作向け。Rust より大幅に遅い) |

見本は [examples/](examples/README.md) にあります: やりたいこと別の小さな記載例(`tips/`)、ガイドのチュートリアル5回(`tutorial/`)、ジャンル別のゲーム(`game/`)。

## 5分で試す

### 0. 見本を動かす

手元で動かす手順です(ブラウザで試すなら [playground](https://lovelygenerator.github.io/omochabox/))。

```sh
# かえるの川わたり(チュートリアル第1回)の台本を流してログを読む
cargo run -p tutorial-frog -- frog examples/tutorial/01-frog/scenarios/road.scn
# 同じゲームを画面で遊ぶ(Macroquad)。ルールのクレートは画面のために1行も変えていない
cargo run -p tutorial-frog-view
# AI・ツール向けの JSON Lines でも出せる
cargo run -p tutorial-frog -- frog examples/tutorial/01-frog/scenarios/road.scn --format jsonl
# 全テスト(単体・不変条件のランダム操作列・スナップショット)
cargo test
```

### 1. ルールを書く

題材は「導火線つきの爆弾」です(完成品は [examples/tips/minimal](examples/tips/minimal))。
新しいクレートを作り、依存に `omochabox` と `omochabox-runtime` を足します。

```toml
[dependencies]
omochabox = "0.1"
omochabox-runtime = "0.1"
```

ルールは純粋関数です。状態を値で受け取り、新しい状態と「何が起きたか」(イベント)を返します。
`#[rule(command)]` は外から与える操作、`#[rule(on_step, order = N)]` は毎ステップ順に適用されるルールです。

```rust
// src/lib.rs
/// 爆弾の状態。導火線の残りステップ数(None = 火がついていない)。
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bomb {
    pub fuse: Option<u32>,
    pub exploded: bool,
}

/// 起きたこと。表示や効果音の判断は含めない。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Lit { fuse: u32 },
    Burning { left: u32 },
    Exploded,
    Ignored,
}

pub type Outcome = omochabox::Outcome<Bomb, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 導火線に火をつける(コマンド)。
    #[rule(command)]
    pub fn light(state: Bomb, fuse: u32) -> Outcome {
        if state.exploded || state.fuse.is_some() || fuse == 0 {
            return Outcome::only_event(state, Event::Ignored);
        }
        Outcome::only_event(
            Bomb {
                fuse: Some(fuse),
                ..state
            },
            Event::Lit { fuse },
        )
    }

    /// 毎ステップ、導火線が1つ燃える。
    #[rule(on_step, order = 1)]
    pub fn burn(state: Bomb) -> Outcome {
        match state.fuse {
            Some(1) => Outcome::only_event(
                Bomb {
                    fuse: None,
                    exploded: true,
                },
                Event::Exploded,
            ),
            Some(n) => Outcome::only_event(
                Bomb {
                    fuse: Some(n - 1),
                    ..state
                },
                Event::Burning { left: n - 1 },
            ),
            None => Outcome::unchanged(state),
        }
    }
}
```

`#[rules]` が `Command`(enum)とルール集合の型 `Rules`(`RuleSet` の実装。`Rules::handle`・`Rules::parse_line` などで使う)を生成します。
シグネチャが規約に合わなければコンパイルエラーになります。

### 2. 台本で動かす

表示の文言はルールの外に書き、CLI に登録します。

```rust
// src/main.rs
use bomb::{Bomb, Event};
use omochabox_runtime::{cli, Narrate};

/// 表示(日本語の文言)はルールの外に書く。
struct BombText;

impl Narrate for BombText {
    type Rules = bomb::rules::Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Lit { fuse } => format!("火がついた(あと{fuse})"),
            Event::Burning { left } => format!("じりじり…あと{left}"),
            Event::Exploded => "ドカン!".to_string(),
            Event::Ignored => "何も起きない".to_string(),
        }
    }

    fn state(state: &Bomb) -> Vec<String> {
        vec![format!("{state:?}")]
    }
}

fn main() -> std::process::ExitCode {
    cli::main(&[cli::Entry::new::<BombText>("bomb")])
}
```

台本はコマンドとステップ進行を並べたテキストです。

```text
light 3      # 火をつける
step 2
show
light 5      # 燃えている間はつけ直せない
step
step
```

```sh
cargo run -p tip-minimal -- bomb examples/tips/minimal/scenarios/bomb.scn
```

```text
[t   0] > light 3  (行1)
         ・火がついた(あと3)
[t   1]
         ・じりじり…あと2
[t   2]
         ・じりじり…あと1
[t   2] > show  (行3)
         → Bomb { fuse: Some(1), exploded: false }
[t   2] > light 5  (行4)
         ・何も起きない
[t   3]
         ・ドカン!
```

何も起きなかったステップ(最後の `step`)は、見出しも出しません。

`--format jsonl` で AI・ツール向けの1行1レコードの出力にもなります(項目は 0.x の間は増えうる。[リファレンス](docs/reference/log.md))。

### 3. テストする

不変条件(= 仕様)を1つの関数に書き、固定シードのランダムな操作列に流します。崩れたらシード・操作・履歴を出して落ちます。
各シードを2回流すので、決定論が崩れていても(`HashMap` の反復順や時刻への依存など)ここで落ちます。

```rust
// tests/invariants.rs
use bomb::{rules::Command, rules::Rules, Bomb, Event};
use omochabox_runtime::testing::Fuzz;

/// 不変条件(= 仕様)。崩れたら理由を返す。
fn check(before: &Bomb, after: &Bomb, events: &[Event]) -> Result<(), String> {
    if before.exploded && after != before {
        return Err("爆発した後に状態が変わった".into());
    }
    if after.exploded && after.fuse.is_some() {
        return Err("爆発したのに導火線が残っている".into());
    }
    if events.contains(&Event::Exploded) != (!before.exploded && after.exploded) {
        return Err("Exploded と「爆発した」が一致しない".into());
    }
    Ok(())
}

#[test]
fn ランダムな操作列でも不変条件が守られる() {
    Fuzz::<Rules>::new()
        .seeds(1..=200)
        .steps(50)
        .command(|rng, _| Command::Light {
            fuse: rng.below(4) as u32,
        })
        .check(check)
        .run();
}
```

```sh
cargo test -p tip-minimal
```

ここまでが「ルールを書く → 動かす → テストする」の一周です。

## 次に読むもの

| やりたいこと | 読むもの |
|---|---|
| 考え方を知りたい | [ガイド 1. omochabox の考え方](docs/guide/01-concepts.md) |
| 手を動かして覚えたい | [ガイド 2. チュートリアル](docs/guide/02-tutorial.md)(1人・2人・3人以上・シーンのある RPG・リアルタイムの2人対戦の5回) |
| やりたいことから探したい | [examples/tips](examples/tips/README.md)(入力待ち・隠れ情報・遊び手と計測・開始局面など 24 項目) |
| 書式・規約を引きたい | [リファレンス](docs/reference/README.md)(ルールの宣言・台本・ログ・CLI・テスト補助・ランタイム) |
| AI と一緒に自分のゲームを作りたい | [ガイド 16. AI と一緒に作る](docs/guide/16-ai.md) と雛形 [GAME_CLAUDE.md](docs/templates/GAME_CLAUDE.md) |

## デモ: 描画の前にテキストで仕様の穴を見つける

小さな RTS の見本(`examples/game/rts/skirmish`)の最初の版には索敵がなく、射程外ですれ違って中央の1組しか戦いませんでした。
画面を作る前に、台本のログを読んで気づけました。

索敵を足した後の台本(`scenarios/battle.scn`)を、ルールを1行も変えずに画面で再生したものです(60ティック目。四角が歩兵・三角が弓兵・丸が騎兵、細い線が進む先、緑の棒が体力)。画面では赤を自分で操作し、青を遊び手と戦わせることもできます。

```sh
cargo run -p game-rts-skirmish-view                                                  # 遊ぶ
cargo run -p game-rts-skirmish-view -- examples/game/rts/skirmish/scenarios/battle.scn  # 台本を再生
```

![skirmish の60ティック目](docs/img/skirmish-battle.png)

## ドキュメント

- [docs/guide/](docs/guide/README.md) — ガイド(考え方・チュートリアル5回・書き方・確かめ方・つなぎ方・指針)
- [docs/reference/](docs/reference/README.md) — リファレンス(ルールの宣言・台本・ログ・CLI・テスト補助・ランタイム)
- [docs/spec.md](docs/spec.md) — 仕様の概要(目的・用語・構成)
- [docs/templates/GAME_CLAUDE.md](docs/templates/GAME_CLAUDE.md) — omochabox を使うゲームのリポジトリ用の AI 指示書の雛形

## ライセンス

次のいずれかを選んで利用できます(デュアルライセンス)。

- Apache License, Version 2.0([LICENSE-APACHE](LICENSE-APACHE))
- MIT License([LICENSE-MIT](LICENSE-MIT))

### 貢献について

明示的に別の意思表示をしない限り、あなたが本プロジェクトに意図的に提出した貢献は、
Apache-2.0 ライセンスの定義に従い、追加の条件なしに上記のデュアルライセンスで提供されるものとします。
