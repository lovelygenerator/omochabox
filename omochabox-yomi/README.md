# omochabox-yomi

omochabox のルールを [yomi](https://github.com/lovelygenerator/yomi-lang)(作者のスクリプト言語)で書くための連携。crates.io には出していません(`publish = false`。リポジトリから使う)。使い方は2つあります。

- [yomi だけで一から書く](#yomi-だけで一から書くruleyomi): コマンド・イベント・文言まで `*.rule.yomi` に書き、Rust を書かずに動かす
- [ルールの中身だけを書く](#ルールの中身だけを書く): コマンドとイベントの型は Rust で宣言し、中身を yomi の `fn` で書く

## yomi だけで一から書く(`*.rule.yomi`)

[playground](https://lovelygenerator.github.io/omochabox/) の「新しく作る」と同じ書き方です。見本は [playground/new/](../playground/new) にあります。

```sh
cd omochabox-yomi
cargo run -- ../playground/new/dice.rule.yomi                              # 誤りと警告を確かめ、コマンドの一覧を出す
cargo run -- ../playground/new/dice.rule.yomi ../playground/new/dice.scn   # 台本を流してログを出す
cargo run -- ../playground/new/dice.rule.yomi --fuzz                       # ランダムなコマンドで実行時エラーを探す
cargo install --path .                                                     # どこからでも omochabox-yomi で呼べるようにする
```

ほかの指定(`--format`・`--expand`・`--core` など)は、引数なしで実行すると出ます。環境変数 `OMOCHABOX_LANG=ja` で日本語になります。`--fuzz` は、実行時エラー(文言と `show` の中も)を見つけると、最小にした再現手順を台本の形で出します。

宣言だけが専用の構文(yomi の[方言](https://github.com/lovelygenerator/yomi-lang/blob/main/spec/host/20-dialects.md) `rule`)で、中身はふつうの yomi です。

| 書き方 | OmochaBOX で当たるもの |
|---|---|
| `state { 名前: 型 = 値 }` | 状態の struct と `Default` |
| `event { 名前(引数: 型) "文言" }` | イベントの enum と `Narrate::event`(文言を省くと値がそのまま出る) |
| `command 名前(引数: 型) { … }` | `#[rule(command)]`。引数は int・bool・str と、値を持たない enum(台本では snake_case) |
| `step 名前 { … }` | `#[rule(on_step, order = N)]`(書いた順。入力を待つ間と、決着した後は動かない) |
| `role P1, P2` | 役割の enum `Role` と `Visibility::roles`。台本・`#!as`・文言の `${…}` では `p1` と出る |
| `finish "結果" if 条件` | `#[rule(status)]` の `Status::finished`(上から順に調べる) |
| `wait 役割 if 条件` | `#[rule(status)]` の `Status::awaiting_from`。役割か「`if 条件`」は省ける |
| `show { "…" }`(`line 式` も1行になる) | `Narrate::state` |
| `emit 出来事` / `require 条件 else 出来事` | 出来事を出す / 条件を満たさなければ出来事を出して終わる。行の先頭に書く |

### 対戦ゲーム(役割と入力待ち)

見本は三目並べ([line3.rule.yomi](../playground/new/line3.rule.yomi))です。

```
role P1, P2

state {
    turn: Role = Role::P1
    // …
}

command put(who: Role, cell: int) {
    require who == s.turn else NotYourTurn(who)
    // …
}

wait s.turn
```

- コマンドは、だれの操作かを `Role` の引数で受け取る(台本では `put p1 5`)。手番でない人の操作は自動では断らないので、`require` で断る
- `wait` に書く役割は、`Role` か `Option<Role>`・`list<Role>` の値。何行でも書け、成り立つものを全部合わせて待つ(2人の同時の入力は `wait Role::P1 if s.p1.is_none()` と `wait Role::P2 if s.p2.is_none()`)。`None` と空の一覧は、だれも待たない
- どれかの `wait` が成り立つ間、`step` は動かない。`finish` が先で、決着していれば待たない。台本の `advance` と `step until awaiting max N` は、入力待ちで止まる
- 決着した後のコマンドも届くので、盤が変わって困るときは `require` で断る
- **役割ごとに情報を隠す書き方はまだない。** `#!as p1` と書けるが、ログは審判と同じで、手札や伏せた札も見える

### Rust のテストから使う

```rust
use omochabox_yomi::rule::{self, Rules, Text};
use omochabox_yomi::yomi_core::Value;

omochabox_yomi::rule_file!(pub Bomb, "bomb.rule.yomi"); // include_str! と同じく、このファイルから見た場所

#[test]
fn 爆発した後は変わらない() {
    rule::fuzz::<Bomb>(-1..=9, |before, after, _events| {
        let exploded = matches!(before.field("exploded"), Some(Value::Bool(true)));
        if exploded && before != after {
            return Err("爆発した後に状態が変わった".into());
        }
        Ok(())
    })
    .run();
}
```

- `rule::fuzz` は、宣言されたコマンドを全部、自動で操作列に入れる(整数の引数は渡した範囲から選ぶ)。実行時エラーと決定論も一緒に確かめる
- `Rules<Bomb>` はほかのルール集合と同じ `RuleSet` なので、`Fuzz`・`Driver`・`testing::parallel` などにそのまま渡せる。文言は `Text<Bomb>`(`cli::Entry::new::<Text<Bomb>>("bomb")`)
- 実行時エラーになると panic せず、`Event::Stopped` を出して決着 `rule_error` になり、それからは動かない。`Fuzz` を自分で組むときは、`check` の中で `rule::sound` を呼んで失敗にする
- コマンドの一覧は実行するまで決まらないので、`RuleSet::COMMANDS` は空。`Coverage::assert_all_commands` や `cli::main` の `--commands` は、コマンドがないものとして扱う(一覧は `Game::describe`、コマンドの漏れは `rule::fuzz` で防ぐ)

### 仕組み

- 変換は `src/rule/rule.yomi`(yomi で書いてある)。コマンドの一覧も `fn` として作るので、Rust 側は yomi のソースを解析しない
- 方言は yomi の不安定な機能(feature `unstable-dialect`)なので、yomi の版を `=` で固定している。上げるときは `tests/rule.rs`(誤りの行と桁も見る)で確かめる

### 制限

- 役割ごとに情報を隠す書き方・開始局面(`#!from`)・時計はない
- `{` の後は改行する。文字列は1行の中で閉じる。`/* */` のコメントと、文字の `'"'` は使えない(`//` と `"\""` を使う)

## ルールの中身だけを書く

- コマンドの型と一覧は、これまでどおり Rust の `#[omochabox::rules]` で宣言する。各ルールの関数は `Script::apply` で yomi の `fn` を呼ぶだけ(コアの `RuleSet` は変えない)
- 状態は yomi の値のまま `State<S>` に持つ(`S` はスクリプトごとの印の型。`ScriptRules` を実装し、`OnceLock` に置いた `Script` を返す)。`State::default()` は `ScriptRules::INIT` の `fn` を呼ぶので、`Fuzz` や `ValueRuntime::default()` がそのまま使える
- yomi の `fn` は `fn 名前(s: 状態, 引数...) -> (状態, list<イベント>)`。イベントは `#[derive(YomiType)]` した Rust の型をパッケージで登録して返す。表示(`Narrate`)は Rust の型のまま書ける
- 乱数は yomi の標準の `rand::Rng`(`use std::rand`)を状態に持つ(`rand::Rng::new(seed)`・`s.rng.between(1, 6)`・`s.rng.ratio(1, 3)` など)。`omochabox::Rng`(xoshiro256++)と同じ生成器・同じ写し方なので、同じシードからは同じ値になり、Rust へ移したときに同じ台本から同じ期待ログが出る。Rust との受け渡しは `to_script_rng`・`from_script_rng`。yomi の `split()` は `omochabox::Rng::jump` と列が違うので、`jump` と同じ列が要るときは `omochabox::jump(&mut s.rng)` を使う

どちらの書き方にも当てはまること:

- **組み込みの乱数(`random`・`xs.shuffle()`・`xs.choose()`・`rand::between` など、`rand::Rng` の値を使わないもの)はルールで使わない。** `fn` を呼ぶたびに VM の乱数が元に戻る(yomi の仕様)ので、エラーにならずに毎回同じ値が出る。必ず状態に持たせた `rand::Rng` から引く
- 実行時エラー(範囲外の添字・桁あふれ・終わらないループなど)は、`Script::call` では `Err`、`Script::apply` では panic になる(`*.rule.yomi` は上のとおり)。どちらもその後の呼び出しは続けられる
- コンパイルの警告は、`Script::new` が標準エラーに出す(自分で扱うなら `Script::compile` と `Script::warnings`)
- VM はスレッドごとに分かれるので、`testing::parallel` で並列に流せる

## 制限

- **試作向け**。ルールの実行は Rust で書いたときより大幅に遅い。スクリプトで素早く試し、固まったら Rust に移す使い方を想定している(移した後も、同じ台本から同じログが出ることで確かめられる)
- `Script::apply` は、`fn` が返した状態の型が引数の状態と違うと panic する。見るのは型の名前までで、型引数の違い(`Box<int>` と `Box<str>`)は見つからない

## 使い方と検証

使い方と検証は `tests/bomb/`(`examples/tips/minimal` の爆弾を yomi で書き、Rust 版と同じ台本から同じログが出ることを確かめる。乱数が `omochabox::Rng` と同じ列を出すことも確かめる)と `tests/frog/`(チュートリアル第1回のかえるの川わたり。台本のログに加えて、ランダムな操作と遊び手の操作列で状態とイベントを1操作ごとに Rust 版と比べる。速さの計測もここ)。`*.rule.yomi` は `tests/rule.rs`。

yomi 0.5 は Rust 1.95 を要求するため、MSRV 1.75 の本体の workspace には入れていない(この crate の `[workspace]` で切り離している。ルートの `Cargo.toml` は公開用と揃えるので `exclude` には足さない)。ビルドはこのディレクトリで `cargo test`。CI は `.github/workflows/yomi.yml`(1.97.0 と 1.95)。
