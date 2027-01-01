# omochabox-yomi

omochabox のルールの中身を [yomi](https://github.com/lovelygenerator/yomi-lang)(作者のスクリプト言語)の純粋な `fn` で書くための連携。crates.io には出していません(`publish = false`。リポジトリから使う)。

- コマンドの型と一覧は、これまでどおり Rust の `#[omochabox::rules]` で宣言する。各ルールの関数は `Script::apply` で yomi の `fn` を呼ぶだけ(コアの `RuleSet` は変えない)
- 状態は yomi の値のまま `State<S>` に持つ(`S` はスクリプトごとの印の型。`ScriptRules` を実装し、`OnceLock` に置いた `Script` を返す)。`State::default()` は `ScriptRules::INIT` の `fn` を呼ぶので、`Fuzz` や `ValueRuntime::default()` がそのまま使える
- yomi の `fn` は `fn 名前(s: 状態, 引数...) -> (状態, list<イベント>)`。イベントは `#[derive(YomiType)]` した Rust の型をパッケージで登録して返す。表示(`Narrate`)は Rust の型のまま書ける
- 乱数は yomi の標準の `rand::Rng`(`use std::rand`)を状態に持つ(`rand::Rng::new(seed)`・`s.rng.between(1, 6)`・`s.rng.ratio(1, 3)` など)。`omochabox::Rng`(xoshiro256++)と同じ生成器・同じ写し方なので、同じシードからは同じ値になり、Rust へ移したときに同じ台本から同じ期待ログが出る。Rust との受け渡しは `to_script_rng`・`from_script_rng`。yomi の `split()` は `omochabox::Rng::jump` と列が違うので、`jump` と同じ列が要るときは `omochabox::jump(&mut s.rng)` を使う

- **組み込みの乱数(`random`・`xs.shuffle()`・`xs.choose()`・`rand::between` など、`rand::Rng` の値を使わないもの)はルールで使わない。** `fn` を呼ぶたびに VM の乱数が元に戻る(yomi の仕様)ので、エラーにならずに毎回同じ値が出る。必ず状態に持たせた `rand::Rng` から引く
- 実行時エラー(範囲外の添字・桁あふれ・終わらないループなど)は、`Script::call` では `Err`、`Script::apply` では panic になる。どちらもその後の呼び出しは続けられる
- VM はスレッドごとに分かれるので、`testing::parallel` で並列に流せる

## 制限

- **試作向け**。ルールの実行は Rust で書いたときより大幅に遅い。スクリプトで素早く試し、固まったら Rust に移す使い方を想定している(移した後も、同じ台本から同じログが出ることで確かめられる)
- `fn` の戻り値の状態が宣言と違う型でも、適用したときには見つからない(後でその値を使うところで失敗する)
- yomi のコンパイルの警告は表示しない

## 使い方と検証

使い方と検証は `tests/bomb/`(`examples/tips/minimal` の爆弾を yomi で書き、Rust 版と同じ台本から同じログが出ることを確かめる。乱数が `omochabox::Rng` と同じ列を出すことも確かめる)と `tests/frog/`(チュートリアル第1回のかえるの川わたり。台本のログに加えて、ランダムな操作と遊び手の操作列で状態とイベントを1操作ごとに Rust 版と比べる。速さの計測もここ)。

yomi 0.5 は Rust 1.95 を要求するため、MSRV 1.75 の本体の workspace には入れていない(この crate の `[workspace]` で切り離している。ルートの `Cargo.toml` は公開用と揃えるので `exclude` には足さない)。ビルドはこのディレクトリで `cargo test`。CI は `.github/workflows/yomi.yml`(1.97.0 と 1.95)。
