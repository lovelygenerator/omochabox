# clippy-determinism: 決定論の予防

**やりたいこと**: 「うっかり決定論を壊すコード」を、書いた時点で警告にしたい。

**使う機能**: `clippy.toml`(`disallowed-types`・`disallowed-methods`)/ `#![deny(clippy::float_arithmetic)]` / `Fuzz` の決定論チェック

## 読む順

1. clippy.toml
2. src/lib.rs
3. tests/determinism.rs(検出の側。悪い例のルールも置いている)

## 試す

```sh
cargo clippy -p tip-clippy-determinism --all-targets
cargo test -p tip-clippy-determinism
```

## ポイント

- 予防: `HashMap`/`HashSet`・`Instant::now`・`SystemTime::now`・浮動小数の演算を、clippy が警告にする。自分のルールのクレートに `clippy.toml` をそのまま置く。
- 検出: `Fuzz` が各シードを2回流して一致を確かめる。ルールの外の可変な状態(`static` など)に頼ると、ここで見つかる。
- 浮動小数はフレームワークとしては禁止していない。ネットワークで交換する値には使わない。

## 自分のゲームに写すとき

このディレクトリごとコピーし、`Cargo.toml` の名前を変える。`version.workspace = true` などと `omochabox.workspace = true` は、自分のワークスペースに合わせて書き換える(例: `omochabox = "0.1"`)。`clippy.toml` も一緒に置く。依存は `omochabox` と `omochabox-runtime` だけ。
