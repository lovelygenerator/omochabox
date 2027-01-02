# omochabox 仕様書

対象: omochabox 0.1

## 1. 目的と範囲

ゲームの面白さを生むルール(メカニクス)を、描画・入力・音・アセット管理から切り離して書く。
画面なしで実行・検証・再現できるようにする。

ゲーム全体を次の3つに分ける。対象は 1 と 2、およびそれをつなぐ外周である。

1. **ゲームメカニクス**: 純粋関数でルールを書くための部品(`Outcome`・`RuleSet`・`#[rules]`)
2. **ランタイム(ブリッジ)**: ルールを実行して状態を保存するアダプタ(`Runtime`)
3. **入出力・描画**: イベントを受けて表示し、入力をコマンドに変える(既存ライブラリに任せる。見本のみ)

対象外: 個々のゲームのゲームデザイン、描画エンジン・ECS の自作。

## 2. 用語

| 用語 | 意味 |
|---|---|
| ルール集合(おもちゃ) | 1つの集約に対するルールの集まり。`#[rules]` を付けたモジュール |
| 集約 | ルール集合が扱う状態全体を表す1つの値(例: skirmish の `Battlefield`) |
| コマンド | 外から集約に与える操作。`#[rule(command)]` の関数から生成される |
| ステップのルール | 毎ステップ order 順に適用するルール。`#[rule(on_step, order = N)]` |
| ステップ | 時間の最小単位。ターン制なら1ターン、リアルタイムなら1ティック |
| イベント | ルールが返す「何が起きたか」。表示・効果音などの判断は含まない |
| ランタイム | ルールを実行し状態を保存するもの(`Runtime` トレイトの実装) |
| 台本 | コマンドとステップ進行を並べたテキスト(`*.scn`) |

## 3. 構成と依存

| クレート | 層 | 内容 | 依存 |
|---|---|---|---|
| `omochabox` | コア | `Outcome`・`RuleSet`・`StepRule` など。`#[rules]` を再公開 | `omochabox-macros` のみ |
| `omochabox-macros` | コア(ビルド時) | `#[rules]` の proc-macro | syn / quote / proc-macro2 |
| `omochabox-bot` | 対戦相手 | 共通の形 `Bot`・先読み `search`・強さ `Skill`・対戦相手 `Npc` | `omochabox` |
| `omochabox-runtime` | ランタイム | `Runtime`・台本・ログ(`Narrate`)・CLI(`cli`)・テスト補助(`testing`)・状態遷移図(`diagram`)・同期(`sync`)・差分(`delta`)・通信(`net`) | `omochabox`・`omochabox-bot` |
| `omochabox-kit` | 部品 | 格子 `Grid` / `DynGrid`・乱数の流れ `streams::split`・予定表 `Agenda` | `omochabox` |
| `omochabox-cli` | 道具 | メカニクスのカタログ・足場の生成・用語リンク(`cargo omochabox`) | なし |
| `omochabox-bevy` / `omochabox-godot` | ブリッジ(workspace の外。crates.io には出さない) | Bevy / Godot の中でルールを動かす | `omochabox`・runtime・各エンジンのクレート |
| `omochabox-yomi` | 連携(workspace の外。crates.io には出さない) | ルールの中身か、ゲームの全部(`*.rule.yomi`)を yomi(スクリプト言語)で書く。試作向け | `omochabox`・runtime・`yomi-core`・`yomi-std` |
| `examples/tips/*` | 見本(やりたいこと別) | `minimal`(README の題材。爆弾)ほか | `omochabox`・runtime |
| `examples/game/<ジャンル>/*` | 見本(ジャンル別のゲーム) | `rts/skirmish` など。1ゲーム = 1クレート(ルール + 表示 + CLI + 台本 + 画面 `view/`) | `omochabox`・runtime |
| `examples/tutorial/<回>-<名前>` | 見本(ガイドのチュートリアル) | 5回分。各回の画面は `view/`(Macroquad) | `omochabox`・runtime |
| `examples/misc/purity` | 検査 | tips・game・tutorial のルールのファイルの純粋さをソースで検査 | なし |

```
描画・入力(各見本の view/)  →  omochabox-runtime  →  omochabox  ←  ルール(各見本の rules ファイル)
```

- 依存は一方向である。
- ルールのファイルは、`omochabox` と部品の `omochabox-kit` だけを使う。見本では、`src/` のうち `main.rs`・`narration.rs`・`bot.rs` 以外がルールのファイルである。`bot.rs`(対戦相手)は `omochabox-bot` も使う。
- ルールのファイルは、runtime・描画・入力・音に依存しない。`examples/misc/purity/tests/purity.rs` がソースを検査する。
- ルールのクレートの実行時の依存に、外部のクレートはない。syn / quote / proc-macro2 はビルド時だけに使う。
- ランタイムは、コアと別のクレートである。ブリッジや通信を足しても、ルールの側の依存は増えない。

## 4. 詳しい仕様

書式・規約・API の約束は [リファレンス](reference/README.md) に書く。

| 内容 | 文書 |
|---|---|
| ルールの宣言・`derive(Arg)`・乱数 | [reference/rules.md](reference/rules.md) |
| 台本の書式 | [reference/scenario.md](reference/scenario.md) |
| ログの形式・役割と見え方 | [reference/log.md](reference/log.md) |
| CLI | [reference/cli.md](reference/cli.md) |
| テスト補助・状態遷移図 | [reference/testing.md](reference/testing.md) |
| ランタイム・通信・画面の作り方 | [reference/runtime.md](reference/runtime.md) |
| 部品(格子・乱数の流れ・予定表) | [reference/kit.md](reference/kit.md) |
| メカニクスのカタログ | [reference/catalog.md](reference/catalog.md) |

考え方と組み立て方は [ガイド](guide/README.md)。
