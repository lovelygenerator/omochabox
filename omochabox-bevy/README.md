# omochabox-bevy

omochabox のルールを [Bevy](https://bevy.org) の中で動かすブリッジ。crates.io には出していません(`publish = false`。リポジトリから使う)。

- 状態の正本は `Runtime` が値で持つ(`Sim` リソース)。ECS は表示用の写し(射影)で、状態を直接書き換えない
- コマンドは `SubmitCommand<R>` メッセージで出す。ルールが返したイベントは `RuleEvent<R>` メッセージで流れる
- `OmochaboxPlugin` が `FixedUpdate` で「コマンドを適用 → 1ステップ」を回す(周期は `Time<Fixed>`)
- `Project` を実装すると、状態とイベントからエンティティ・コンポーネントを作る/更新する/消す処理を書ける(`ProjectPlugin`)

使い方と検証は `tests/bridge.rs`。前半はスケジュールを `Update` に変えて `app.update()` で回し、後半は既定の `FixedUpdate` を `TimePlugin` と `TimeUpdateStrategy::ManualDuration` で回す(画面の更新とティックの速さが違っても、コマンドが落ちず一度だけ適用され、ティックの数が経過時間で決まる)。
Bevy は新しい Rust を要求するため、MSRV 検証の対象になる本体の workspace には入れていない
(ルートの `Cargo.toml` の `exclude`)。ビルドはこのディレクトリで `cargo test`。
