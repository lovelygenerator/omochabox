# 12. 表示とランタイム

[目次](README.md) / 前: [11. 遊び手と計測](11-policy.md) / 次: [13. オンライン](13-online.md)

ルールは画面を知らないので、同じルールを CLI でもゲームエンジンでも動かせます。この章では、ルールに文言と画面を付ける方法を説明します。

## 12.1 3つのクレートに分ける

```
描画(view) → omochabox-runtime → omochabox ← ルール(rules)
```

| クレート | 中身 | 依存 |
|---|---|---|
| ルール | 状態・コマンド・ステップのルール・イベント・不変条件・見え方 | `omochabox` だけ |
| 表示・CLI | 文言(`Narrate`)・登録表(`ENTRIES`)・`main.rs` | ルール・`omochabox-runtime` |
| 画面 | 描画・入力・音(Macroquad・Bevy・Godot など) | ルール・`omochabox-runtime`・描画のライブラリ |

チュートリアルでは、ルールと表示を1つのクレートに置きます。runtime を使うのは `main.rs` と `narration.rs` だけで、ルールのファイルは使いません。画面は別のクレート(`view/`)です。

文言をルールと分けるのは、ルール・ランタイム・表示が別のクレートだと、Rust の孤児ルールでルール集合の型に表示のトレイトを直接実装できないからです。表示の側に型(`FrogText`)を作り、`Narrate` を実装して `type Rules = …` で対象を指します。

## 12.2 ランタイム

ルールの実行と状態の保存は `Runtime`(アダプタ)が担います。外周(台本・CLI・画面)は `Runtime` だけを使います。

```rust
pub trait Runtime<R: RuleSet> {
    fn command(&mut self, command: R::Command) -> Vec<R::Event>;
    fn step(&mut self) -> Vec<R::Event>;
    fn tick(&self) -> u64;
    fn state(&self) -> &R::State;
}
```

| ランタイム | 中身 |
|---|---|
| `ValueRuntime` | 状態を値として持つ標準のもの。`from_state` で途中の状態から、`from_snapshot` で写しから始められる |
| `Recorded` | 別のランタイムを包み、コマンドをステップ数つきで記録する。`replay` で別のランタイムに再生できる |
| `delta::Tracked` | 別のランタイムを包み、ステップごとの差分を取り出せるようにする([13.4](13-online.md#134-差分だけを送る)) |
| `net::Lockstep` | 通信でそろえながら進める([13. オンライン](13-online.md)) |

```rust
let mut sim = Recorded::new(ValueRuntime::<Rules>::default());
sim.command(Command::Start { seed: 1 });
sim.step();
// …
let again = replay(sim.log(), ValueRuntime::<Rules>::default(), sim.tick());
assert_eq!(again.state(), sim.state()); // 決定論なので同じ状態になる
```

ランタイムは `main` の1か所で選びます。ルールはどのランタイムで動いているかを知りません。

## 12.3 画面を付ける

画面がすることは3つだけです([第1回](02-1-frog.md))。

1. **時間を進める**: ティック制なら固定の刻み(第1回は 10Hz)で `sim.step()` を呼ぶ。画面のフレームレートとは別に数える。ターン制・行動駆動なら、そろったとき・操作のときだけ
2. **入力をコマンドに変える**: キーやクリックを `Command` にして `sim.command(…)` に渡す
3. **描く**: 状態とイベントを読んで描く。演出(死んだときの輪・ダメージの数字)はイベントから作る

```rust
// 入力 → コマンド
if is_key_pressed(KeyCode::Up) {
    let events = sim.command(Command::Hop { dir: Dir::Up });
    effects.react(&events); // 演出はイベントから
}
// 固定の刻みで進める
acc += get_frame_time();
while acc >= TICK_SECONDS {
    let events = sim.step();
    effects.react(&events);
    acc -= TICK_SECONDS;
}
draw(sim.state());
```

- 1ティックの実時間・動きの補間・演出の長さは、画面の側で決めます。ルールは時間の長さを知りません
- 画面の側で浮動小数を使ってかまいません(ルールに戻さない限り)
- 隠れ情報のあるゲームでは、見え方の関数 `view(state, Some(自分))` から描きます([第2回](02-2-duel.md))
- 相手役(自動で遊ぶ相手)はルールではないので、画面の側に置きます
- 台本の再生は、`scenario::header` で先頭の指定を、`scenario::parse` で操作の行を読み、同じランタイムに当てます

## 12.4 状態の正本はランタイム、描画やエンジンは写し

Bevy のようなエンジンや ECS と組み合わせるときも、**状態の正本はランタイムが値で持ちます**。ECS 側は、状態とイベントから表示用の写し(エンティティ・コンポーネント)を作るだけです。

- ECS 側から状態を直接書き換えません。変更はコマンドだけです
- コマンドを経ない変更は、決定論・リプレイ・オンライン・テストを壊します
- ブリッジは別のクレートに置き、`omochabox-runtime` にエンジンの依存を入れません

リポジトリには、Bevy のブリッジ [omochabox-bevy](../../omochabox-bevy) と、Godot のブリッジ [omochabox-godot](../../omochabox-godot)(画面は GDScript)があります。どちらも crates.io には出していません。`omochabox-bevy` の部品は次のとおりです。

| 部品 | 役目 |
|---|---|
| `Sim` | ランタイムを持つ `Resource`。状態は `Sim::state()` で読む |
| `SubmitCommand` | コマンドを出すメッセージ。次の固定の更新でまとめて当てる |
| `RuleEvent` | ルールが返したイベントを流すメッセージ |
| `Project` | 状態とイベントから、エンティティ・コンポーネントを作る・変える・消す(利用者が書く) |

固定の更新(`FixedUpdate`)で「コマンドを当てる → 1ステップ」を回し、その後に `Project` が写しを更新します。

ルールの中身のほうを差し替える連携として、スクリプト言語 yomi で書く [omochabox-yomi](../../omochabox-yomi) もあります。コマンドやイベントまで yomi だけで書いて、台本を流すこともできます(試作向け。Rust で書いたルールより大幅に遅い)。

## 12.5 自分のランタイムを書く

`Runtime` を実装すれば、ほかの仕組みでもルールを動かせます。約束は次のとおりです。

- `command` と `step` は、ルール集合の `Rules::handle` と `Rules::step` を当てて、返ったイベントを返す
- `tick` はステップの数(コマンドでは増えない)
- `state` は今の状態の参照。状態の正本を持つのはランタイム

既存のランタイムを包む形(`Recorded`・`Tracked` のように内側のランタイムに当ててから何かをする)にすると、組み合わせて使えます。

## やりたいこと別の見本

- 記録と再生・写し: `examples/tips/replay-snapshot`
- Macroquad の画面: 各チュートリアルと小競り合い(`examples/game/rts/skirmish`)の `view/`

## 次へ

[13. オンライン](13-online.md)では、複数の人の状態をそろえる方法を説明します。
