# playground

見本のゲーム12本(チュートリアル5回と、小競り合い・砂漠の隊商・リバーシ・チェス・将棋・五目並べ・10階のローグライク)をブラウザで遊び、台本を書き換えてログを読むページです。かえるの川わたりと、画面のない爆弾(README の「5分で試す」)は、ルールもその場で書き換えられます。「新しく作る」では、ルールを一から作れます。サーバは使わず、静的なファイルだけで動きます。

- **画面**: 各見本の `view/` を、そのまま wasm にしたもの。ルールも画面のコードも、手元で動かすものと同じです
- **台本**: 見本の台本を選ぶか書き換えると、ログがその場で変わります。「台本を最初から再生」で、新しいゲームに同じ台本を流します(遊んでいた盤面の続きではありません)。再生している行は、台本の欄で色が付きます
- **ルール**: かえると爆弾は、見本と同じルールを yomi(スクリプト言語)で書いたものを「ルール」の欄で書き換えられます。書き換えると、ログはすぐに、画面は「自分で遊ぶ」か「台本を最初から再生」を押したときに変わります。誤りは行と理由が出ます
- **新しく作る**: コマンド・状態・出来事・決着を自分で宣言します(書き方はページの「書き方」と、下の「新しく作るの方言」)。ひな形を3つ用意しています。宣言からコマンドのボタンができ、押すと台本の終わりに1行足して流し直し、`show` で書いた今の状態を出します。書きかけは、そのブラウザ(`localStorage`)に残ります
- **言葉**: 日本語と英語。始めはブラウザの言葉に合わせ、右上のボタンで切り替えると、そのブラウザに残ります。変わるのはページの文・誤りの文・ログの枠・「新しく作る」のひな形です。見本の台本・イベントの文言・ルールのコメントは日本語のままです
- **共有リンク**: ゲームと台本(と、書き換えたルール)を、縮めてアドレスの `#` の後ろに入れます。サーバには何も送りません

画面の操作にはキーボード(ゲームによってはマウス)が要ります。スマートフォンでは、台本とログだけを試せます。

## 手元で動かす

要るのは Rust と Node(22 以上)だけです。

```sh
rustup target add wasm32-unknown-unknown
node playground/build.mjs      # playground/dist/ に書き出す
node playground/serve.mjs      # http://localhost:8000/
```

## 構成

| 場所 | 役割 |
|---|---|
| `games.json` | 載せるゲームの一覧(表示名・説明・操作は `en` に英語も書く。クレート・画面の大きさ・操作・最初に開く台本) |
| `log/` | 台本を実行してログを返す wasm。見本の登録表(`ENTRIES`)をそのまま使う。本体の workspace の外 |
| `new/` | 「新しく作る」のひな形(`*.rule.yomi` と台本 `*.scn`。英語は `*.en.rule.yomi` と `*.en.scn`。一覧は `build.mjs`) |
| `rules/` | yomi で書き換えたルールと、「新しく作る」のルールを動かす wasm。ログ(`playground_rules`)と、かえるの画面(`frog-rules`)の2つ。コマンド・文言・画面は見本のものを使い、ルールの中身だけを差し替える。本体の workspace の外(Rust 1.95 以上) |
| `src/` | ページ(HTML・CSS・JavaScript。変換せずに置く)。画面は iframe、ログは Web Worker で動かす |
| `build.mjs` / `serve.mjs` | 書き出しと、手元で見るためのサーバ |
| `tests/` | 書き出したものの検査 |

ルールの欄の元のソースは、`omochabox-yomi/tests/` の `frog.yomi`・`bomb.yomi`(`games.json` の `rules`)です。Rust 版と同じ結果になることは、そこのテストが確かめています。`rules/Cargo.lock` は、画面の JavaScript と Macroquad の版をそろえるためにリポジトリに入れています。

画面の大きさ(`width`・`height`)は、各 `view/` の `window_conf` の値と同じにします。

ページに文を足すときは、日本語と英語の両方を書きます。JavaScript は `t("日本語", "英語")`(`src/lang.js`)、HTML は `data-en`(中にリンクなどがある文は `lang="ja"` と `lang="en"` を並べる)、Rust は `tr!("日本語", "英語")`(`log/src/io.rs`)、方言の誤り(`rule.yomi`)は1つの文字列に `日本語␟英語` と書きます。

## 新しく作るの方言

「新しく作る」の欄は、yomi の[方言](https://github.com/lovelygenerator/yomi-lang/blob/main/spec/host/20-dialects.md) `rule` です。宣言だけが専用の構文で、中身はふつうの yomi です。

| 書き方 | OmochaBOX で当たるもの |
|---|---|
| `state { 名前: 型 = 値 }` | 状態の struct と `Default` |
| `event { 名前(引数: 型) "文言" }` | イベントの enum と `Narrate::event`(文言を省くと値がそのまま出る) |
| `command 名前(引数: 型) { … }` | `#[rule(command)]`。引数は int・bool・str と、値を持たない enum(台本では snake_case) |
| `step 名前 { … }` | `#[rule(on_step, order = N)]`(書いた順。決着した後は動かない) |
| `finish "結果" if 条件` | `#[rule(status)]` |
| `show { "…" }`(`line 式` も1行になる) | `Narrate::state` |
| `emit 出来事` / `require 条件 else 出来事` | 出来事を出す / 条件を満たさなければ出来事を出して終わる。行の先頭に書く |

- 変換は `rules/src/new_game/rule.yomi`(yomi で書いた約560行)。コマンドの一覧も `fn` として作るので、Rust 側は yomi のソースを解析しない
- 台本とログは、yomi の値をそのまま持つルール集合(`rules/src/new_game.rs` の `NewRules`)で、ほかのゲームと同じ `omochabox-runtime` のものを使う
- 方言は yomi の不安定な機能(feature `unstable-dialect`)なので、版は `rules/Cargo.lock` で固定する。上げるときは `rules/tests/new_game.rs`(誤りの行と桁も見る)で確かめる

## 検査

```sh
(cd playground/log && cargo test)
(cd playground/rules && cargo test)
node --test playground/tests/log.test.mjs       # 全部の台本のログが、期待ログと一致するか
# Chromium で12本を起動し、台本を再生する(Playwright が要る)
npm install --no-save --no-package-lock --prefix playground playwright
(cd playground && npx playwright install chromium)
node --test playground/tests/browser.test.mjs
```

## 制限

- 台本の再生では、`step until` と `advance`(長さが状態で決まる進め方)は画面に流しません。小競り合い・かえるの川わたり・2人の陣取りは、その行の前までを再生します
- 画面の文字は英数字だけです
- ルールの書き換えで、イベントや引数の型(`game::…`)・コマンド・元からある `fn` と状態のフィールドの名前は変えられません(フィールドや `fn` を足すのは自由です)。かえるの盤の絵は見本の定数から描くので、盤の大きさ・巣の位置・列の模様を変えると、ルールには効きますが絵は変わりません(ページにもそう出ます)
- 「新しく作る」には、役割(`#!as`)・開始局面(`#!from`)・時計・入力待ちがありません。文字列は1行の中で閉じ、`{` の後は改行します
- 書き換えたルールの wasm は大きいので(圧縮して約 2MB が2つ)、書き換えたときに初めて読み込みます
