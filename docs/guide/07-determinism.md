# 7. 決定論

[目次](README.md) / 前: [6. 隠れ情報と役割](06-visibility.md) / 次: [8. 台本](08-scenario.md)

再現できない不具合は、直すのに時間がかかります。この章では、同じ操作から必ず同じ結果が出るようにルールを書く方法と、崩れたときの見つけ方を説明します。

## 7.1 同じ入力なら、必ず同じ結果

omochabox のルールは、同じ状態に同じコマンド列を当てれば、必ず同じ状態とイベントになるように書きます。これが守られていると、次のことが同じ仕組みで成り立ちます。

- 台本の期待ログが毎回同じになる
- コマンド列を残せばリプレイできる(`Recorded` / `replay`)
- `Fuzz` の失敗をシードで再現できる
- オンラインで全員が同じ状態になる(ロックステップ)

## 7.2 使うもの

| 使うもの | 理由 |
|---|---|
| 整数の座標・値 | 環境によって結果が変わらない |
| `omochabox::Rng`(状態に持つ) | シードから決まる乱数。生成する列は版をまたいで変えない約束 |
| `BTreeMap` / `BTreeSet` | 反復の順がキーの順に決まる |
| 同時解決 | ステップの初めの状態で全員の判断を決めてから、まとめて当てる。処理の順で結果が変わらない |

乱数のシードは、`start` などのコマンドの引数で渡し、状態の `Rng` に入れます。台本はいつも `Default` の状態から始まるので、シードを台本に書けば毎回同じゲームになります。

```rust
#[rule(command)]
pub fn start(state: Crossing, seed: u64) -> Outcome {
    // …
    Outcome::only_event(Crossing::new(seed), Event::Started { seed })
}

impl Crossing {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        // 列ごとのずれを乱数から決める(LANES の順に引く)
    }
}
```

乱数を引く順も結果の一部です。「列の順に引く」のように、引く順を設計書に書いておきます。

## 7.3 使わないもの

| 使わないもの | 理由 | 代わり |
|---|---|---|
| `HashMap` / `HashSet` | 反復の順が実行ごとに変わる | `BTreeMap` / `BTreeSet` |
| 時刻の取得(`Instant::now` など) | 実行するたびに違う | 経過はステップ数で数える |
| 浮動小数の演算 | 環境によってわずかに違いうる | 整数・固定小数点・整数の角度と sin の表 |
| 外部の乱数(`rand` など) | シードの扱いと生成する列が版で変わりうる | `omochabox::Rng` |
| ファイル・ネットワーク | 外の世界に依存する | ルールの外(画面・CLI)で扱い、コマンドにして渡す |

## 7.4 予防: clippy の設定

ルールのクレートに、見本の `clippy.toml` をそのまま置きます。

```toml
disallowed-types = [
    { path = "std::collections::HashMap", reason = "反復順が実行ごとに変わり、決定論が崩れる。BTreeMap を使う" },
    { path = "std::collections::HashSet", reason = "反復順が実行ごとに変わり、決定論が崩れる。BTreeSet を使う" },
]
disallowed-methods = [
    { path = "std::time::Instant::now", reason = "時刻はルールの入力にしない。経過はステップ数で数える" },
    { path = "std::time::SystemTime::now", reason = "時刻はルールの入力にしない。経過はステップ数で数える" },
]
```

さらに `lib.rs` の先頭に、浮動小数の演算を禁止する指定を置きます。

```rust
#![deny(clippy::float_arithmetic)]
```

`cargo clippy` で、紛れ込んだ使い方が見つかります。

## 7.5 検出: 二度流しと状態ハッシュ

- `Fuzz` は各シードを2回流し、操作列・イベント・最後の状態が一致するかを既定で確かめます(`Fuzz::determinism`)。予防をすり抜けたものもここで見つかります
- `Fuzz` のコマンドを作る関数・遊び手は、渡された乱数と状態だけから作ります。遊び手が自分で外部の乱数を使うと、二度流しが一致しません
- 通信では、ティックごとに状態のハッシュ(`sync::state_hash`。`Debug` 表記の FNV-1a 64bit)を比べ、最初にずれたティックを見つけます(`first_desync`。[第5回](02-5-paint.md))。`Debug` を手で書いて値を省くと、ずれを見逃すので注意します

## やりたいこと別の見本

- clippy の設定: `examples/tips/clippy-determinism`
- シード付きの乱数: `examples/tips/seeded-random`

## 次へ

[8. 台本](08-scenario.md)では、操作の列をテキストに書いて流す方法を説明します。
