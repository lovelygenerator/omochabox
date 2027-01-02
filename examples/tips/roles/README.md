# roles: 見る人ごとに伏せる

**やりたいこと**: 隠れ情報(伏せた札・隠した数)を、見る人ごとのログで伏せたい。

**使う機能**: `Visibility`(`roles`・`event_scope`・`command_scope`)・`Scope::All` / `Only` / `Redacted`・`NarrateAs::state_as`・`Entry::with_roles`・台本の `#!as`・CLI の `--as`

## 読む順

1. src/lib.rs(`Visibility` の実装と、見え方の関数 `view`)
2. src/narration.rs(伏せた形の文言と `NarrateAs`)
3. scenarios/round.scn と round_guesser.scn(同じ操作を審判と当てる人から見る)
4. tests/roles.rs(全部の役割について伏せ漏れを確かめる)

## 試す

```sh
cargo run -p tip-roles -- hide examples/tips/roles/scenarios/round.scn --as guesser
cargo test -p tip-roles
```

## ポイント

- 誰に何が見えるかはルール。表示の側ではなく、ルール集合の型に `Visibility` を実装する。
- 伏せる値はイベントの型で表す(`number: Option<u8>` の `None`)。審判(役割を指定しない見る人)は常に全部を見る。
- コマンドの引数だけは伏せられないので、隠したい引数を含むコマンドは行ごと本人だけ(`Scope::Only`)にする。
- 伏せるのはログと表示まで。ロックステップの通信では相手のプログラムから隠せない。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.2"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
