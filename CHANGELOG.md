# 変更履歴

このファイルは [Keep a Changelog](https://keepachangelog.com/ja/1.1.0/) の形式に従う。
バージョンは [セマンティックバージョニング](https://semver.org/lang/ja/) に従う。
0.x の間は、破壊的変更(最低サポートの Rust の引き上げを含む)で minor を上げる。

## [未リリース]

### 追加
- `omochabox-yomi`: コマンド・イベント・文言まで yomi だけで書いた `*.rule.yomi`(playground の「新しく作る」と同じ書き方)を、手元で動かせるようにした。コマンド `omochabox-yomi` が台本の実行・コマンドの一覧・ランダムな操作列での検査(`--fuzz`)をし、Rust のテストからは `rule_file!` と `rule::fuzz` で使える
- `omochabox-yomi`: `*.rule.yomi` に役割(`role P1, P2`)と入力待ち(`wait 役割 if 条件`)を足し、対戦ゲームを yomi だけで書けるようにした。入力を待つ間は `step` が動かず、`advance`・`step until awaiting`・`#!as` が使える(役割ごとに情報を隠す書き方はまだなく、`#!as` のログは審判と同じ)。`const` などの値を何行にも分けて書けるようにした。playground の「新しく作る」に三目並べのひな形を足した

### 変更
- `omochabox-yomi`: `Script::new` がコンパイルの警告を標準エラーに出す。誤りの文を読める形(`モジュール:行:桁: error: 文`)にした。yomi の版を 0.5.2 に固定した

### 修正
- `omochabox-yomi`: `fn` が返した状態の型が違うとき、次に使うところではなく、その `fn` を呼んだところで見つかるようにした

## [0.2.0] - 2027-01-02

表示の言葉の既定を英語に変え、対戦相手のクレートを足した。公開するクレートは6つになった(`omochabox-bot` が増えた)。

### 0.1 からの移り方
- `Cargo.toml` の版を `"0.2"` にする。0.1 の公開 API はそのまま使える
- 期待ログ(`*.expected.txt`)を使っているときは、差がログの枠だけなのを確かめてから `BLESS=1` で作り直す
- これまでどおり日本語で出すには、環境変数 `OMOCHABOX_LANG=ja` を付けて実行する

### 追加
- 対戦相手のクレート `omochabox-bot`: 画面とテストの両方から呼べる共通の形 `Bot` / `Sight` / `ask`、2人・完全情報のゲームの先読み `search`(`Position` / `Look`)、強さ `Skill`(読む深さ・間違える割合・選ぶ幅)、対戦相手 `Npc`(名前・強さ・性格)
- `testing::Seats::bot`: 対戦相手をテスト・計測の席に着ける
- メッセージの言葉 `omochabox::Lang`(`current` / `set` / `scope`)
- 見本のゲーム4本: リバーシ・チェス・将棋・五目並べ(`examples/game/boardgame/`)。どれも強さと性格の違う対戦相手を選べる
- ブラウザの [playground](https://lovelygenerator.github.io/omochabox/): 見本12本を遊び、台本を書き換えてログを読む。かえると爆弾はルールも書き換えられ、ルールを一から書くこともできる

### 変更
- rustdoc・コンパイルエラーを英語にした。実行時のエラー・CLI の使い方・テスト補助の文は既定を英語にし、環境変数 `OMOCHABOX_LANG=ja` でこれまでの日本語にできる(プログラムからは `omochabox::Lang`)。ゲームの文言(`Narrate`)は、これまでどおり書いた言葉で出る
- **text と brief のログの枠の既定を英語にした**(`(行3)` → `(line 3)`、`■ 終了: clear(stars=2)` → `■ finished: clear (stars=2)`、`順位` → `rank`、折りたたみの行など)。`OMOCHABOX_LANG=ja` なら日本語の枠で出る。`testing::assert_snapshots` は環境変数によらず英語の枠で比べるので、期待ログを使っているときは、差が枠だけなのを確かめてから `BLESS=1` で作り直す。JSON Lines の形は変わらない
- `omochabox_cli::Kind::label` が、既定では英語(`scaffold` / `part` / `feature`)を返す。カタログの中身(ルールの文・用語)と生成するファイルは日本語のまま
- README を英語にし、日本語版を `README.ja.md` に分けた(リポジトリと5クレート)
- playground を日本語と英語で切り替えられるようにした

## [0.1.0] - 2027-01-01

初めての公開。5つのクレート(`omochabox` / `omochabox-macros` / `omochabox-runtime` / `omochabox-kit` / `omochabox-cli`)を同じ版で出す。

### 追加

#### ルールの宣言(`omochabox` / `omochabox-macros`)
- `#[omochabox::rules]` と `#[rule(...)]`: 純粋関数のルールから `Command`・`Rules`(`RuleSet` の実装)を生成する。種類は `command`・`command, staging`(仕込み)・`on_step, order = N`・`step_when`(と `always`)・`guard`(全部のコマンドの前の共通の判定)・`status`・`clock`。規約に合わないシグネチャや台本の組み込みの語と同じ名前はコンパイルエラー
- 診断値つきの結果 `Traced`(コマンドの戻り値に、状態にもイベントにも載らない診断値を添える。`RuleSet::Diag` / `handle_traced`)
- `Outcome`(順の合成 `then`、持ち上げ用の `map_state` / `map_events`)・`RuleSet`(`handle` / `step` / `parse_line` / `format_command` など)・`StepRule`
- 進行の状態 `Status`(`Running` / `AwaitingInput { from }` / `Finished { result, attributes, ranking }`)
- 引数の列挙と番号 `#[derive(omochabox::Arg)]`(名前・別名・接頭辞つきの番号・値を包む列挙子)
- 決定論のための部品: シード付きの乱数 `Rng`(生成する列は版をまたいで変えない)と、先読み用の `Reseed`
- 1行の書式 `quote_arg` / `split_line`(空白・記号・改行を含む引数も1行で往復する)、直列化 `Wire`、差分 `Diff`
- 役割ごとの見え方 `Visibility` / `Scope` / `Seen`(役割から見たイベント `event_as`)と、役割から見た状態・出してよいコマンド `Observe`(`view` / `may_issue`)

#### 実行・台本・CLI(`omochabox-runtime`)
- ランタイム `Runtime` と `ValueRuntime`・`Recorded` / `replay`
- 台本(`.scn`): `step` / `show` / `@T` / `@+N` / `repeat` / `def` / `call` / `advance` / `step until finished|awaiting|clock … max N`、先頭の指定 `#!from` / `#!as` / `#!format` / `#!quiet`
- ログ: 人が読む text(繰り返しの折りたたみつき)・機械が読む JSON Lines・操作の行を省く brief
- 表示 `Narrate` / `NarrateAs` / `DebugText`、開始局面 `Starts`、CLI `cli::main`(`--as` / `--referee` / `--from` / `--format` / `--commands` / `--expand`)。`--commands --format jsonl` はルール集合の説明(コマンドと引数の型・毎ステップのルール・役割・開始局面)を JSON の1行で出す(`Entry::describe_json`。引数の型の表記は `CommandSpec::types`)
- 状態遷移図 `diagram::Diagram`(Mermaid)。各状態から目標に届くかの総当たり `Diagram::reaching`(探索した遷移は `Reaching::transitions`。詰みの判定の確認用)

#### テスト補助(`omochabox_runtime::testing`)
- 固定シードの操作列で不変条件を確かめる `Fuzz`(決定論・コマンドの往復・生成漏れの検査つき。不変条件が崩れたら操作列を最小化した再現手順を添える。`Fuzz::shrink`)
- 遊び手 `Policy` / `Fixed` / `Lookahead`(操作ごとのイベントを受け取る `Policy::observe`、仕込みのコマンドの後の `Policy::observe_staged`)、役割から見た状態と見えたイベントだけで選ぶ席ごとの遊び手 `RolePolicy` / `Seats` / `seen_by`、網羅の集計 `Coverage`(コマンド・イベントの種類・ラベル・決着の結果。直後の状態も見るラベル `labeler_in` / `Fuzz::labeler_in`)、計測 `Tally` / `Stats`(値の分布 `histogram`)、選択の幅 `Fuzz::options` / `Fuzz::ignored` / `Choices`(コマンドの使用回数と割合・無効操作の割合・使われなかったコマンド・有効手の数の分布)、戦略の総当たり表 `Matchup` / `Side` / `Record`(勝率の行列・陣営の偏り・支配される戦略・三すくみ)と3人以上の卓の `Seating` / `Placing`(作戦ごとの1位率・平均順位・席順の偏り・2人ずつの比べ)、展開の推移 `Fuzz::trace` / `Swing` / `Tally::swings`(逆転回数・最後の逆転の時期・最大差・接戦の割合・逆転の幅・時点ごとの差)、状態の到達数 `Fuzz::reach` / `Reach`(到達した異なる状態の数・1回あたりの分布・実行を足すごとの増え方)
- シードを分けて `Fuzz` を並列に流す `parallel`(1つのスレッドで流したのと同じ列を返す)
- 手書きのテストの進め役 `Driver`(条件まで進める `step_until`、台本をまるごと流す `script`、最後のコマンドの診断値 `last_diag`)、診断値の不変条件 `Fuzz::check_diag` / `FuzzRun::diags`、台本のスナップショット `assert_snapshots`

#### 部品(`omochabox-kit`)
- 格子 `Grid<T, W, H>`(大きさを型で決める)と `DynGrid<T>`(大きさを値で持つ)。升の位置はゲームの型に `Coord` を実装して使い、隣り方は `Four` / `Eight` などの `Neighborhood` で選ぶ。並びは読む順
- 用途ごとに重ならない乱数の流れ `streams::split`(並びは版をまたいで変えない)
- 何手目に何が起きるかの予定表 `Agenda` / `Entry`

#### 通信の土台
- `sync`: 同じティックのコマンドの並び順 `CommandQueue`、状態ハッシュ `state_hash` / `first_desync`、`Snapshot`、遅れて届いたコマンドを写しからやり直して取り込む `Rollback`
- `delta`: 差分で状態を追う `Tracked` / `Replica`
- `net`: 最小のロックステップ `Lockstep`(`Message` / `Transport` / `Loopback`)と、正本をホストだけが持ち役割ごとの見え方だけを送る `Host` / `Client` / `Update`(届いたコマンドは `Observe::may_issue` で確かめる)。再送と認証は扱わない

#### メカニクスのカタログ(`omochabox-cli`。`cargo omochabox`)
- カタログ: 足場・機能・部品の 12 項目。各項目はルールの文・用語(名前・別名・識別子・意味)・使う機能・目的のタグ・見本を持つ。`pattern list` / `search` / `show`(`--json` で1行の JSON)
- 足場の生成 `pattern apply`(状態機械・待ち時間・資源): ルールのモジュール・`Fuzz` の不変条件のテスト・台本を一度だけ生成する(上書きしない)
- ゲームのワークスペースの雛形 `new`(ルール・表示と CLI・台本・AI 向けの指示書と設計書の雛形)。そこで足場を生成すると、モジュールと CLI の登録表にも足す
- 用語集 `terms` と文書への用語リンク `annotate`(複数の文書にまとめて): 文書の用語にリンクを付け、末尾に用語の節を付ける。文書の用語集の表も読む
- 依存なし(標準ライブラリだけ)

#### 見本と文書
- やりたいこと別の記載例 `examples/tips/`、チュートリアル5回 `examples/tutorial/`、見本のゲーム3本 `examples/game/`(RTS・ボードゲーム・ローグライク。Macroquad の画面つき)
- ガイド `docs/guide/`・リファレンス `docs/reference/`・雛形 `docs/templates/`
- Bevy へのブリッジ `omochabox-bevy`、Godot へのブリッジ `omochabox-godot`(GDExtension。画面は GDScript)、ルールの中身を yomi(スクリプト言語)で書く連携 `omochabox-yomi`(試作向け)。どれも crates.io には出さない

### 互換性について
- text と JSON Lines のログの項目は、0.x の間は増えうる。読む側は知らない `type` や項目を無視すること
- 変種や項目が増えうる型には `#[non_exhaustive]` を付けている
- `sync::fnv1a64` と `omochabox::Rng` は、版をまたいで同じ値を返す

### 最低サポートの Rust
- 1.75(公開する5クレートのみ。`examples/` は対象外)。CI で確かめる
- 引き上げるのは、欲しい言語機能・標準ライブラリがあるとき、または依存の更新で下限が上がるときだけ

[0.2.0]: https://github.com/lovelygenerator/omochabox/releases/tag/v0.2.0
[0.1.0]: https://github.com/lovelygenerator/omochabox/releases/tag/v0.1.0
