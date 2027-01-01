# frontier 仕様

見本のゲーム(ボードゲーム)/ クレート: `game-boardgame-frontier` / ルール集合の名前(CLI): `frontier`(役割 `spectator`・`p1`〜`p4` は `--as`)
最終更新: 2026-12-06 / 状態: 実装済み

## 1. 概要

- **一言で**: 2〜4人が六角形の砂漠に野営地・宿場町・街道を建て、サイコロで資源を集め、交易し、先に目標点に達した人が勝つボードゲーム
- **この見本で見せること**:
  - **複数人を同時に待つ**: 7 の捨て札では該当する全員を、申し出では答えていない全員を待つ(`Status::awaiting_from`)。捨て札を入れる順は結果に効かない
  - **一部の人にだけ見える出来事**: 奪った札は奪った人と奪われた人だけ、買った計画カードの種類は買った人だけに見える(`Visibility` の `Redacted`)。決着まで伏せた得点(記念碑)で勝てる
  - **決着の形**: 勝者・各席の得点・順位(同点は同じ組)を `Status::Finished` の結果のラベル・属性・順位で返す。手番の上限で打ち切ったときも順位を出す
  - **グラフの計算を純粋関数で**: 隊商路(自分の街道の最長の道筋。他人の建物で分断される)と、頂点・辺・タイルの識別子(`v12`・`e30`・`h5`)
  - **選べる操作をルールと同じ検査で**: 遊び手と画面は、ルールの受理の検査(`check::*`)と選べる操作の一覧(`choices`)だけを使い、検査を写さない
  - **遊び手と画面**: 建設を優先する遊び手(`bot::Builder`)と、p1 を人が操作し、ほかの席を遊び手が動かす画面(`view/`)
- **時間の進み方**: ターン制・行動駆動。`on_step` は使わない。1コマンド = 1つの行動。`clock`(`#[rule(clock)]`) は手番の通し番号(初期配置の間は 0)。決着まで常に `AwaitingInput`
- **プレイヤー**: 席 `p1`〜`p4`(人数は設定で 2〜4)。手番は p1 → p2 → … の順に回る

5つの問い:

| 問い | 答え |
|---|---|
| 状態は何か | 盤(地形・数字・市場)・建物・街道・各席(手札・計画カード・衛兵の数)・銀行・計画カードの山札・砂嵐・称号・局面・乱数 |
| 誰がいつ操作するか | 手番の席(サイコロ・建設・交易・計画カード)。7 の捨て札は該当する全員、申し出への答えは手番でない全員 |
| 時間はどう進むか | 1コマンド = 1つの行動。手番を終えると次の席へ |
| 誰に何が見えないか | ほかの席の手札の内訳・計画カードの種類・奪った札・記念碑(決着まで)・山札の並び・シード |
| どう終わるか | 手番の席が目標点に達したら勝ち(`p2_win` など)。手番の上限で `timeout`。属性に各席の得点、順位 |

### 1.1 完成の定義

- [x] 初期配置から決着(勝利と手番の上限の両方)まで、CLI と台本で通しで遊べる
- [x] 仕込みを除く全コマンドが台本で1回以上使われ、`Ignored` の全理由が `Fuzz` か台本で出る(`testing::Coverage`)
- [x] 7 の捨て札(複数人)・砂嵐・衛兵・敷石・豊作・買い占め・席どうしの交易(成立・全員の拒否・取り下げ)・市場の交易(4:1・3:1・2:1)・銀行の不足・隊商路の移動と分断・守備隊・得点のカードでの勝利に、台本で到達できる
- [x] 観戦者視点のログに資源の種類(手札)・計画カードの種類・奪った札が出ず、席の視点では自分の分だけが出る
- [x] 捨て札を全順列で入れても最後の状態が一致するテストがある
- [x] 遊び手(全員が同じ遊び手)が、上限の手番の前に決着まで届くシードがある
- [x] 建設を優先する遊び手(`bot::Builder`)だけの卓が、無効な操作をせず上限の前に決着する
- [x] 画面(Macroquad)で p1 を人が操作し、ほかの席を遊び手が動かして遊べる。台本も再生できる(ルールのクレートは変えない)
- [x] 不変条件(11 章)を `Fuzz` が確かめ、`cargo test` が通る

### 1.2 流れ

```mermaid
stateDiagram-v2
  [*] --> Setup
  Setup --> BeforeRoll: 2巡目の最後の街道(手番 1・p1)
  BeforeRoll --> Main: roll(7 以外)
  BeforeRoll --> Discard: roll = 7 で、手札が 8 枚以上の席がある
  BeforeRoll --> Storm: roll = 7 で捨てる席がない / guard
  Discard --> Storm: 該当の全席が discard した
  Storm --> Main: raid(7 から)
  Storm --> BeforeRoll: raid(サイコロの前の guard から)
  Main --> Storm: guard
  Main --> FreeTrails: paving
  BeforeRoll --> FreeTrails: paving
  FreeTrails --> Main: 2本置いた / 置けない
  FreeTrails --> BeforeRoll: (サイコロの前の paving から)
  Main --> Trade: offer
  Trade --> Main: deal / withdraw / 全員が reject
  Main --> BeforeRoll: pass(次の席)
  Main --> Over: pass で手番の上限
  BeforeRoll --> Over: 手番の席が目標点(R-090)
  Main --> Over: 手番の席が目標点(R-090)
  FreeTrails --> Over: 手番の席が目標点(R-090)
```

## 2. 用語集

| 日本語 | 識別子 | 説明 |
|---|---|---|
| 卓 | `Game` | 集約。盤・建物・街道・各席・銀行・計画カードの山札・砂嵐・局面・乱数 |
| 席 | `Seat` | `p1`〜`p4`。添字 0〜3 |
| 席の集合 | `SeatSet` | 席のビット集合(1バイト) |
| 盤 | `Board` | 19 のタイル(地形と数字)と 8 つの市場。作った後は変わらない |
| タイル | `HexId` / `Terrain` | `h1`〜`h19`。地形は塩田・香木林・機織り村・オアシス・銅山・砂丘 |
| 頂点 | `VertexId` | `v1`〜`v54`。野営地・宿場町を置く交点 |
| 辺 | `EdgeId` | `e1`〜`e72`。街道を置く |
| 資源 | `Resource` | `salt`(塩)・`spice`(香料)・`cloth`(布)・`water`(水)・`copper`(銅)。この順が全ての「資源の順」 |
| 資源の組 | `Bundle` | 資源ごとの枚数(`[u8; 5]`)。書式は `salt=2,copper=1`、空は `-`(K-11) |
| 建物 | `Building` / `BuildingKind` | 持ち主と種類(`Camp` 野営地 / `Town` 宿場町) |
| 市場 | `Market` | 2 つの頂点に付く。`Any`(3:1)か `Only(Resource)`(その資源だけ 2:1) |
| 銀行 | `Game::bank` | 資源の残り。最初は各 20 枚 |
| 砂嵐 | `Game::storm` | 1つのタイルにいる。いるタイルは生産しない |
| 計画カード | `PlanKind` | `guard`(衛兵)・`paving`(敷石)・`plenty`(豊作)・`hoard`(買い占め)・`monument`(記念碑 = 得点のカード) |
| 山札 | `Game::deck` | 計画カードの山札。先頭から引く |
| 今の手番の札 | `SeatState::fresh` | この手番に買った計画カード。手番の終わりに `ready` へ移る |
| 得点 | `vp` | 公開の得点(建物と称号)+ 記念碑。K-20 |
| 公開の得点 | `public_vp` | 記念碑を除いた得点。誰にでも見える |
| 称号 | `Title` | `TradeRoute`(隊商路)・`Garrison`(守備隊)。各 2 点 |
| 街道の長さ | `trail_length` | 同じ辺を2度通らず、他人の建物のある頂点を通り抜けない、自分の街道の最長の道筋(K-30) |
| 申し出 | `Offer` | 手番の席が出す交易の条件(渡す組・受け取る組)と、他の席の答え |
| 答え | `Answer` | `Pending` / `Accepted` / `Rejected` |
| 待つ席 | `waiting_for` | 今コマンドを受け付ける席の昇順の並び(R-095) |
| 見る人 | `Option<Role>` | `None`(審判)/ `Some(Role::Spectator)`(観戦者)/ `Some(Role::Seat(席))`。役割 `Role` に審判を入れず、`None` で表す(見本の規約) |
| 見え方 | `View` | 見る人に見せてよい状態だけを持つ値(R-096) |
| 順位表 | `Standings` | 決着の結果・得点・順位(K-22)。`Status::Finished` の属性と順位はここから作る |
| 結果のラベル | `p2_win` / `timeout` | `Status::Finished::result` に入れる短い種類 |

## 3. 状態

```rust
// 形の見取り図。コードそのものではない
struct Config { players: u8, seed: u64, layout: Layout, target: u8, max_turns: u32 }
enum Layout { Fixed, Random }
struct Board { terrain: [Terrain; 19], number: [u8; 19] /* 砂丘は 0 */, markets: [(EdgeId, Market); 8] }
struct Building { owner: Seat, kind: BuildingKind }
struct SeatState {
    hand: Bundle,
    ready: Vec<PlanKind>,   // 使える計画カード(記念碑を含む)。種類の順に並べる
    fresh: Vec<PlanKind>,   // この手番に買った計画カード。種類の順
    guards: u8,           // 使った衛兵の数
}
struct Offer { from: Seat, give: Bundle, get: Bundle, answers: [Answer; 4] }
enum Resume { BeforeRoll, Main }
enum Phase {
    Setup { index: u8, camped: Option<VertexId> },  // index は 0..2N。camped は置いたばかりの野営地
    BeforeRoll,
    Discard { pending: SeatSet, owed: [u8; 4] },     // owed は席ごとに捨てる枚数
    Storm { resume: Resume },
    Main,
    Trade { offer: Offer },
    FreeTrails { left: u8, resume: Resume },
    Over { result: String },
}
struct Game {
    config: Config, board: Board, phase: Phase,
    current: Seat, turn: u32,          // turn は通常の手番の通し番号(初期配置の間は 0)
    plan_played: bool, offers: u8,       // この手番に計画カードを使ったか・申し出の回数
    vertices: [Option<Building>; 54], edges: [Option<Seat>; 72],
    seats: Vec<SeatState>,              // 人数分
    bank: Bundle, deck: Vec<PlanKind>, storm: HexId,
    route: Option<Seat>, garrison: Option<Seat>,
    rigged: Option<(u8, u8)>,           // 仕込み: 次の roll の目
    rng: Rng,                           // 進行用(K-40)
}
```

| 項目 | 型 | 初期値 | 範囲・制約 |
|---|---|---|---|
| `Config::players` | `u8` | 4 | 2〜4 |
| `Config::seed` | `u64` | 1 | 任意(0 も可) |
| `Config::layout` | `Layout` | `fixed` | `fixed`(10 章の盤)/ `random`(K-41) |
| `Config::target` | `u8` | 10 | 3〜20(初期配置の 2 点では勝たない) |
| `Config::max_turns` | `u32` | 0 | 0 = 上限なし。上限 10,000 |
| `SeatState::hand` | `Bundle` | 空 | 各資源 0〜20 |
| `SeatState::guards` | `u8` | 0 | 0〜12 |
| `Game::bank` | `Bundle` | 各 20 | 各 0〜20 |
| `Game::deck` | `Vec<PlanKind>` | 23 枚をシャッフル(K-42) | 0〜23 枚 |
| `Game::storm` | `HexId` | 砂丘のタイル | 1つ |
| `Game::turn` | `u32` | 0 | 初期配置の後に 1。`max_turns` 以下 |
| `Game::offers` | `u8` | 0 | 0〜3(R-063) |

**局面**: 8 種類(1.2 の流れ)。

| 局面 | 待つ席 | 受け付けるコマンド(仕込みを除く) |
|---|---|---|
| `Setup` | 置き順の席(K-01) | `camp`(野営地がまだ)/ `trail`(野営地を置いた後)。最初の配置の前だけ `setup` |
| `BeforeRoll` | 手番の席 | `roll` `guard` `paving` `plenty` `hoard` |
| `Discard` | `pending` の全席 | `discard` |
| `Storm` | 手番の席 | `raid` |
| `Main` | 手番の席 | `trail` `camp` `town` `buy` `guard` `paving` `plenty` `hoard` `offer` `bank` `pass` |
| `Trade` | 手番の席と、答えが `Pending` の席 | 手番の席: `deal` `withdraw` / 他の席: `accept` `reject` |
| `FreeTrails` | 手番の席 | `trail`(費用なし) |
| `Over` | なし | なし(全部 `Ignored(GameOver)`) |

**初期状態**: `Game::default()` = 既定の `Config` で R-010 と同じ手順で作った卓。局面は `Setup { index: 0, camped: None }`、手番の席は p1。盤は決まった配置(10 章)、山札はシード 1 でシャッフル済み。`setup` コマンドで設定を変えると卓を作り直す。

## 4. コマンド

すべて第1引数が席(`seat: Seat`)。例: `camp p1 v12`、`discard p3 salt=2,copper=2`、`raid p1 h5 p3`。

| コマンド | 引数 | 局面 | 効果 |
|---|---|---|---|
| `setup` | `seat, players: u8, seed: u64, layout: Layout, target: u8, max_turns: u32` | `Setup` で何も置いていないとき | R-010 |
| `camp` | `seat, at: VertexId` | `Setup` / `Main` | R-020 / R-050 |
| `trail` | `seat, at: EdgeId` | `Setup` / `Main` / `FreeTrails` | R-021 / R-051 / R-073 |
| `town` | `seat, at: VertexId` | `Main` | R-052 |
| `buy` | `seat` | `Main` | R-053 |
| `roll` | `seat` | `BeforeRoll` | R-030 |
| `discard` | `seat, cards: Bundle` | `Discard` | R-033 |
| `raid` | `seat, at: HexId, victim: Victim` | `Storm` | R-035 |
| `guard` | `seat` | `BeforeRoll` / `Main` | R-071 |
| `paving` | `seat` | `BeforeRoll` / `Main` | R-072 |
| `plenty` | `seat, cards: Bundle` | `BeforeRoll` / `Main` | R-074 |
| `hoard` | `seat, resource: Resource` | `BeforeRoll` / `Main` | R-075 |
| `offer` | `seat, give: Bundle, get: Bundle` | `Main` | R-060 |
| `accept` | `seat` | `Trade` | R-061 |
| `reject` | `seat` | `Trade` | R-061 |
| `deal` | `seat, partner: Seat` | `Trade` | R-062 |
| `withdraw` | `seat` | `Trade` | R-064 |
| `bank` | `seat, give: Resource, get: Resource` | `Main` | R-065 |
| `pass` | `seat` | `Main` | R-080 |

**仕込みのコマンド**(`#[rule(command, staging)]`。台本・テストの局面づくり用)

| コマンド | 引数 | 局面 | 効果 |
|---|---|---|---|
| `grant` | `seat, cards: Bundle` | `Over` 以外 | R-100 |
| `rig` | `a: u8, b: u8`(各 1〜6) | `Over` 以外 | R-101 |
| `stack` | `kind: PlanKind` | `Over` 以外 | R-102 |

仕込みのコマンドは席を取らない(`grant` は渡す相手の席)。手番・局面の検査をしない。

**引数の型**

- `Seat`: `p1`〜`p4`。`derive(Arg)` の列挙(人数の外の席は `NoSuchSeat`)
- `VertexId` / `EdgeId` / `HexId`: `v12` / `e30` / `h5`。`#[derive(omochabox::Arg)]` の番号(`#[arg(prefix = "v", min = 1)]`。接頭辞と 1 以上の整数、数字だけでも読む)。範囲の外の番号(`v99`)は読めるが、コマンドは `NoSuchPlace`
- `Resource` / `PlanKind` / `Layout`: `derive(Arg)`(snake_case の名前)
- `Bundle`: K-11
- `Victim`: 席(`p3`)か `none`。`FromStr` を手で書く

無効なコマンドは `Ignored { seat: Option<Seat>, reason }`。判定は表の上から順に、最初に当てはまった理由。

| 理由 | 意味 |
|---|---|
| `GameOver` | 決着の後 |
| `NoSuchSeat` | その席はない(人数の外) |
| `AlreadyStarted` | `setup`: 何か置いた後 |
| `BadSetup` | `setup`: 設定が 3 章の範囲の外 |
| `WrongPhase` | その局面では受け付けないコマンド |
| `NotYourTurn` | 手番(初期配置では置き順)の席でない。`Trade` で `deal` / `withdraw` を他の席が、`accept` / `reject` を手番の席が出した |
| `NotWaiting` | `discard`: 捨てる必要のない席・もう捨てた席 / `accept` `reject`: もう答えた席 |
| `NoSuchPlace` | 頂点・辺・タイルの番号が範囲の外 |
| `Occupied` | その頂点・辺にもう建物・街道がある |
| `TooClose` | 隣の頂点に建物がある(距離の規則) |
| `NotConnected` | 自分の街道・建物につながっていない(初期配置の街道は、置いたばかりの野営地に接していない) |
| `NotYourCamp` | `town`: 自分の野営地でない |
| `NoPieces` | 手元の駒(街道・野営地・宿場町)がない |
| `NotEnough` | 資源が足りない(費用・捨てる札・申し出・答え・市場の交易) |
| `DeckEmpty` | `buy`: 山札が空 |
| `NoCard` | 使える(`ready` の)その計画カードがない。この手番に買った札だけを持つときも |
| `AlreadyPlayed` | この手番にもう計画カードを使った |
| `WrongCount` | `discard`: 枚数が捨てる枚数と違う / `plenty`: 2 枚でない |
| `BankEmpty` | 銀行にその資源が足りない(`plenty` / `bank`) |
| `SameHex` | `raid`: 砂嵐を今と同じタイルに置こうとした |
| `BadVictim` | `raid`: 奪える相手がいるのに `none`・相手がそのタイルに建物を持たない・手札がない・自分 |
| `BadTrade` | `offer`: どちらかの組が空・同じ資源が両方にある / `bank`: 渡す資源と受け取る資源が同じ |
| `TooManyOffers` | `offer`: この手番の申し出が上限(3 回) |
| `NotAccepted` | `deal`: 相手が受けていない |
| `BadDice` | `rig`(仕込み): 目が 1〜6 の外 |

## 5. ルール

### 5.1 卓と初期配置

```
R-010 卓の設定
  いつ: setup コマンド
  条件: Setup で index = 0 かつ camped = None(何も置いていない)、設定が 3 章の範囲内
  結果: 卓を作り直す: 盤(layout が fixed なら 10 章、random なら K-41)、建物・街道は空、
        各席の手札は空、銀行は各 20、山札は 23 枚を K-42 でシャッフル、砂嵐は砂丘、
        称号なし、current = p1、turn = 0、局面 Setup { index: 0, camped: None }。Configured
  備考: setup を出す席は誰でもよい(手番の検査をしない)。人数の外の席は NoSuchSeat
```

```
R-020 初期配置の野営地
  いつ: camp コマンド、Setup で camped = None
  条件: 置き順の席(K-01)、頂点が空いていて隣の 3 頂点に建物がない(距離の規則)
  結果: 野営地を置く。camped = Some(at)。Camped { seat, at }。
        index ≥ 人数(2巡目)なら、at に接するタイルごとに(砂丘を除く)その資源を 1 枚、銀行から受け取る(K-02)。StartingResources
        R-031 の称号の判定(街道の分断はまだ起きないが、手順を共通にする)
```

```
R-021 初期配置の街道
  いつ: trail コマンド、Setup で camped = Some(v)
  条件: 置き順の席、辺が空いていて、端の一方が v
  結果: 街道を置く。TrailBuilt { seat, at, free: true }。R-031。
        index += 1、camped = None。index = 2 × 人数 なら初期配置を終える: SetupEnded、R-081(手番 1 を p1 で始める)
```

### 5.2 サイコロと生産

```
R-030 サイコロ
  いつ: roll コマンド
  条件: BeforeRoll、手番の席
  結果: 目 a, b を決める(rigged があればそれを使い rigged = None、なければ K-40 で a, b の順に引く)。Rolled { seat, a, b, sum }。
        sum ≠ 7 → R-032(生産)→ Main
        sum = 7 → 手札が 8 枚以上の席(手番の席を含む、席の順)ごとに、捨てる枚数 = 手札 / 2(切り捨て)。DiscardRequired { seat, count }。
                  1 席以上なら Discard { pending, owed }、なければ Storm { resume: Main }
```

```
R-031 称号の判定
  いつ: 街道・野営地を置いた後(R-020 R-021 R-050 R-051 R-073)と、衛兵を使った後(R-071)
  結果: 隊商路(K-31)と守備隊(K-32)を判定し直す。変わったら TitleChanged { title, from, to }
```

```
R-032 生産
  いつ: R-030 で sum ≠ 7
  条件: 常に
  結果: 数字が sum で砂嵐のいないタイルごとに、接する頂点の建物の持ち主に、野営地 1・宿場町 2 を割り当てる。
        資源ごとに K-03 で配る。受け取った席ごとに(席の順)Produced { seat, cards }。
        配らなかった資源ごとに(資源の順)Shortage { resource, owed }
```

```
R-033 捨て札
  いつ: discard コマンド
  条件: Discard で、席が pending にある、cards の合計 = owed[席]、cards ⊆ 手札
  結果: 手札から cards を銀行へ戻す。pending から外す。Discarded { seat, cards }(公開)。
        pending が空になったら Storm { resume: Main }
  備考: 入力の順に依存しない。各席の手札と銀行だけが変わり、最後の状態は順序によらない
```

```
R-035 砂嵐
  いつ: raid コマンド
  条件: Storm、手番の席、at ≠ 今の storm。
        奪える相手 = at に接する頂点に建物を持ち、手札が 1 枚以上ある、手番の席以外の席。
        奪える相手がいれば victim はその1人、いなければ victim = none
  結果: storm = at。StormMoved { seat, at }。
        victim が席なら、その手札から K-43 で 1 枚を引き、手番の席の手札へ移す。Stole { thief, victim, card }(card は2人にだけ見える。6 章)。
        局面を resume へ(BeforeRoll か Main)
```

### 5.3 建設

```
R-050 野営地
  いつ: camp コマンド、Main
  条件: 手番の席、頂点が空いていて距離の規則を満たす、その頂点に自分の街道が接している、
        手元の野営地(5 − 盤の野営地の数)が 1 以上、費用(10 章)がある
  結果: 費用を銀行へ。野営地を置く。Camped { seat, at }。R-031(他人の街道が分断されることがある)
```

```
R-051 街道
  いつ: trail コマンド、Main
  条件: 手番の席、辺が空いている、つながる(K-33)、手元の街道(14 − 盤の街道の数)が 1 以上、費用がある
  結果: 費用を銀行へ。街道を置く。TrailBuilt { seat, at, free: false }。R-031
```

```
R-052 宿場町
  いつ: town コマンド
  条件: Main、手番の席、その頂点が自分の野営地、手元の宿場町(4 − 盤の宿場町の数)が 1 以上、費用がある
  結果: 費用を銀行へ。野営地を宿場町に置き換える(野営地の駒は手元に戻る)。TownBuilt { seat, at }
```

```
R-053 計画カードを買う
  いつ: buy コマンド
  条件: Main、手番の席、山札が空でない、費用がある
  結果: 費用を銀行へ。山札の先頭の 1 枚を fresh に足す。Bought { seat, kind }(kind は本人にだけ見える。6 章)
  備考: 記念碑は買った手番から得点に入る(K-20)。R-090 でその場で勝ちうる(ほかの計画カードと違い、買った手番から効く)
```

### 5.4 交易

```
R-060 申し出
  いつ: offer コマンド
  条件: Main、手番の席、offers < 3、give と get がどちらも空でない、同じ資源が両方に 1 枚以上ない、give ⊆ 手札
  結果: offers += 1。Trade { offer }(答えは手番の席以外が Pending、人数の外と手番の席は Rejected 扱いで待たない)。Offered { seat, give, get }
```

```
R-061 答える
  いつ: accept / reject コマンド
  条件: Trade、手番でない席、その席の答えが Pending。accept は get ⊆ その席の手札
  結果: 答えを Accepted / Rejected にする。Answered { seat, accept }。
        全員の答えが Rejected になったら(Pending も Accepted もない)Main に戻る。OfferClosed { seat: 手番の席, reason: AllRejected }
```

```
R-062 成立
  いつ: deal コマンド
  条件: Trade、手番の席、partner の答えが Accepted、give ⊆ 手番の席の手札、get ⊆ partner の手札
  結果: 手番の席の give を partner へ、partner の get を手番の席へ。Traded { seat, partner, give, get }。Main に戻る
  備考: 答えが Pending の席が残っていても成立できる。受けた席が複数なら手番の席が選ぶ
```

```
R-063 申し出の上限
  いつ: R-060
  結果: 1 手番の申し出は 3 回まで(遊び手が手番を終えないことを防ぐ。U-04)
```

```
R-064 取り下げ
  いつ: withdraw コマンド
  条件: Trade、手番の席
  結果: Main に戻る。OfferClosed { seat, reason: Withdrawn }
```

```
R-065 市場の交易
  いつ: bank コマンド
  条件: Main、手番の席、give ≠ get、手札の give ≥ 比率(K-04)、銀行の get ≥ 1
  結果: give を比率の枚数だけ銀行へ、get を 1 枚受け取る。BankTraded { seat, give, count, get }
  備考: 1 回のコマンドで 1 枚だけ受け取る。何枚も欲しければ繰り返す
```

### 5.5 計画カード

使う計画カードは `ready` から1枚取り除く(衛兵は `guards` に数え、他は捨てる)。共通の条件(表の順に判定): 局面が `BeforeRoll` か `Main`、手番の席、`plan_played` が偽(`AlreadyPlayed`)、`ready` にその種類がある(`NoCard`)。使ったら `plan_played = true`。記念碑は使えない(コマンドがない)。

```
R-071 衛兵
  いつ: guard コマンド
  結果: guards += 1。GuardPlayed { seat, guards }。R-031(守備隊)。
        Storm { resume: 今の局面(BeforeRoll か Main)}。捨て札はない
```

```
R-072 敷石
  いつ: paving コマンド
  結果: PavingPlayed { seat }。left = min(2, 手元の街道)。
        left = 0 または置ける辺(K-33)がないなら、そのまま元の局面へ(FreeTrailsEnded { seat, placed: 0 })。
        そうでなければ FreeTrails { left, resume: 今の局面 }
```

```
R-073 敷石の街道
  いつ: trail コマンド、FreeTrails
  条件: 手番の席、辺が空いている、つながる(K-33)
  結果: 費用なしで街道を置く。TrailBuilt { seat, at, free: true }。R-031。left −= 1。
        left = 0、手元の街道が 0、または置ける辺がないなら FreeTrailsEnded { seat, placed } → resume
```

```
R-074 豊作
  いつ: plenty コマンド
  条件: 共通の条件、cards の合計が 2(WrongCount)、銀行に cards がある(BankEmpty)
  結果: 銀行から cards を受け取る。PlentyPlayed { seat, cards }
  備考: 条件を満たさないときはカードを使わない(plan_played も変えない)
```

```
R-075 買い占め
  いつ: hoard コマンド
  結果: 他の全席(席の順)から resource を全部、手番の席へ移す。Hoarded { seat, resource, taken: [(席, 枚数)] }(0 枚の席も含む)
```

### 5.6 手番の終わりと勝利

```
R-080 手番を終える
  いつ: pass コマンド
  条件: Main、手番の席
  結果: 手番の席の fresh を ready へ移す(種類の順に並べ直す)。plan_played = false、offers = 0。TurnEnded { seat, turn }。
        max_turns > 0 かつ turn = max_turns なら R-091(timeout)。
        そうでなければ current = 次の席(K-01)、R-081
```

```
R-081 手番を始める
  いつ: R-021(初期配置の終わり)・R-080
  結果: turn += 1。BeforeRoll。TurnStarted { turn, seat }。R-090(他人の手番中に目標点に届いていた席は、ここで勝つ)
```

```
R-090 勝利の判定
  いつ: 受け付けた全コマンドの後(Ignored を除く)と R-081 の後。局面が Setup・Over のときは判定しない
  条件: 手番の席の vp(K-20、記念碑を含む)≥ target
  結果: 記念碑を持つ全席(席の順)について Revealed { seat, monuments }。Won { seat, vp }。
        Over { result: "<席>_win" }。Finished { result, ranking }(K-22)
  備考: 手番でない席が目標点に届いても勝たない。その席は自分の次の手番の R-081 で勝つ
```

```
R-091 手番の上限
  いつ: R-080 で turn = max_turns
  結果: Revealed(R-090 と同じ)。Over { result: "timeout" }。Finished { result, ranking }(K-22)
```

### 5.7 待つ席・見え方・順位表(ゲーム側の公開関数)

```
R-095 待つ席 waiting_for(&Game) -> Vec<Seat>
  Setup: 置き順の席(K-01)/ BeforeRoll・Storm・Main・FreeTrails: 手番の席 /
  Discard: pending の席 / Trade: 手番の席と、答えが Pending の席 / Over: 空。いずれも席の昇順
  status(#[rule(status)]) は Over なら Finished { result }、それ以外は AwaitingInput(awaiting_roles は空でない。I-09)
  clock(#[rule(clock)]) は Some(turn)
```

```
R-096 見え方 view(&Game, Option<Role>) -> View
  全員: 盤・建物・街道・砂嵐・銀行・局面(捨てる枚数・申し出と答えを含む)・手番・各席の手札の枚数・計画カードの枚数(ready と fresh の別)・
        使った衛兵の数・称号・公開の得点・街道の長さ・山札の枚数
  本人(Seat(自分))と審判: 自分の手札の種類と枚数・計画カードの種類・記念碑を含む得点
  審判だけ: 全席の手札・計画カードの種類、山札の並び、rigged
  決着の後: 全員に全席の記念碑の数と得点(Revealed の後なので)
  View は乱数(rng)を持たない(審判も)
```

```
R-097 選べる操作 choices(&View, Seat) -> Vec<Command>
  その席が今受け付けられる、仕込みでないコマンドのうち、引数を列挙できるもの(置ける頂点・辺、奪える相手、出せる答え、bank の組、pass など)。
  ルールの受理の検査と同じ関数(`check::camp` / `check::trail` / …)を使う。
  discard・offer・plenty の資源の組は列挙しない(多すぎるので、遊び手が自分で組む)
```

```
R-098 順位表 standings(&Game) -> Option<Standings>
  Over のときだけ Some。K-22
```

### 5.8 仕込み

```
R-100 資源を配る(仕込み)
  いつ: grant コマンド
  条件: Over 以外、席が人数の内、銀行に cards がある
  結果: 銀行から cards をその席へ。Granted { seat, cards }(審判のみ)
```

```
R-101 次の目(仕込み)
  いつ: rig コマンド
  条件: Over 以外、a・b が 1〜6
  結果: rigged = Some((a, b))。Rigged { a, b }(審判のみ)。次の R-030 で使い、乱数を消費しない
```

```
R-102 山札の先頭(仕込み)
  いつ: stack コマンド
  条件: Over 以外、山札にその種類がある
  結果: 山札の中でその種類の最初の 1 枚を取り出して先頭へ置く。Stacked { kind }(審判のみ)。乱数を消費しない
```

仕込みの無効は `Ignored`(理由は `GameOver` / `NoSuchSeat` / `BankEmpty` / `BadDice`(rig の目が範囲の外)/ `NoCard`(stack の種類が山札にない))。

### 5.9 解決の順序

- 席の順は p1, p2, p3, p4(添字の昇順)。生産・捨てる枚数・買い占め・公開は席の順にイベントを出す
- 資源の順は salt, spice, cloth, water, copper。`Shortage` と、手札から1枚を引く K-43 の並びはこの順
- 1つのコマンドのイベントの順: 本体のイベント → 称号の変化(隊商路 → 守備隊)→ 勝利の判定(R-090)
- 乱数は進行用の1系統(K-40)で、引く順はサイコロ(a → b)・奪う札(K-43)だけ。山札のシャッフル(K-42)は卓を作るときだけ。盤の生成(K-41)は別の系統で、状態に持たない

## 6. イベント(名前は安定した識別子として扱う)

| イベント | 中身 | 公開範囲 | ルール |
|---|---|---|---|
| `Configured` | `players, seed, layout, target, max_turns` | 全員 | R-010 |
| `Camped` | `seat, at` | 全員 | R-020 / R-050 |
| `StartingResources` | `seat, cards` | 全員 | R-020 |
| `TrailBuilt` | `seat, at, free` | 全員 | R-021 / R-051 / R-073 |
| `SetupEnded` | なし | 全員 | R-021 |
| `TurnStarted` | `turn, seat` | 全員 | R-081 |
| `Rolled` | `seat, a, b, sum` | 全員 | R-030 |
| `Produced` | `seat, cards` | 全員 | R-032 |
| `Shortage` | `resource, owed` | 全員 | R-032 |
| `DiscardRequired` | `seat, count` | 全員 | R-030 |
| `Discarded` | `seat, cards` | 全員 | R-033 |
| `StormMoved` | `seat, at` | 全員 | R-035 |
| `Stole` | `thief, victim, card` | **`card` は thief と victim(と審判)だけ**。他の人には「1 枚奪った」 | R-035 |
| `TownBuilt` | `seat, at` | 全員 | R-052 |
| `Bought` | `seat, kind` | **`kind` は seat(と審判)だけ**。他の人には「1 枚買った」 | R-053 |
| `Offered` | `seat, give, get` | 全員 | R-060 |
| `Answered` | `seat, accept` | 全員 | R-061 |
| `Traded` | `seat, partner, give, get` | 全員 | R-062 |
| `OfferClosed` | `seat, reason`(`withdrawn` / `all_rejected`) | 全員 | R-061 / R-064 |
| `BankTraded` | `seat, give, count, get` | 全員 | R-065 |
| `GuardPlayed` | `seat, guards` | 全員 | R-071 |
| `PavingPlayed` / `FreeTrailsEnded` | `seat` / `seat, placed` | 全員 | R-072 / R-073 |
| `PlentyPlayed` | `seat, cards` | 全員 | R-074 |
| `Hoarded` | `seat, resource, taken` | 全員 | R-075 |
| `TitleChanged` | `title, from, to, size`(`size` は持ち主の街道の長さか衛兵の数。持ち主なしは 0) | 全員 | R-031 |
| `TurnEnded` | `seat, turn` | 全員 | R-080 |
| `Revealed` | `seat, monuments` | 全員 | R-090 / R-091 |
| `Won` | `seat, vp` | 全員 | R-090 |
| `Finished` | `result, ranking`(K-22 の文字列) | 全員 | R-090 / R-091 |
| `Ignored` | `seat: Option<Seat>, reason` | 出した席と審判 | 4 章 |
| `Granted` / `Rigged` / `Stacked` | `seat, cards` / `a, b` / `kind` | 審判のみ | R-100〜R-102 |

見え方はルール集合の型の `Visibility`(`event_scope` / `command_scope`)の `_` なしの `match` で決める。役割は `spectator` / `p1`〜`p4`(審判は役割に含めない)。

- 一部の人にだけ見える出来事(奪った札・買った計画カードの種類)は `Scope::Redacted` にし、ほかの役割には伏せた値(`card: None` / `kind: None`)を見せる。文言は「p1 が p3 から 1 枚奪った」「p2 が計画カードを 1 枚買った」
- `Ignored` は出した席と審判だけ。`setup` の行はシードを含むので、出した席と審判だけ。仕込みの行とその出来事は審判だけ
- 表示の型は1つ(`RefereeText`)で、役割から見た `show` は `NarrateAs::state_as`(`view(state, Some(役割))`)。人数の外の席から見ると、`show` は「その席はない」と出し、出来事は観戦者と同じに伏せる

## 7. 計算式

```
K-01 置き順と手番
  初期配置: index = 0..2N(N は人数)。index < N なら席 = p(index+1)、そうでなければ席 = p(2N − index)。
            例: 4 人なら p1 p2 p3 p4 p4 p3 p2 p1
  通常の手番: 次の席 = (今の添字 + 1) % N。手番 1 は p1
```

```
K-02 最初の資源
  2 つ目の野営地(index ≥ N)の頂点に接するタイル(1〜3 枚)ごとに、砂丘以外ならその資源を 1 枚。
  銀行は各 20 枚、1 人最大 3 枚・4 人で最大 12 枚なので、足りなくならない
```

```
K-03 生産の配分(銀行が足りないとき)
  資源 r について、owed[s] = 席 s に割り当てた枚数、total = Σ owed[s]。
  total ≤ bank[r] → 全員に owed[s] を配る。
  total > bank[r] かつ owed[s] > 0 の席が 1 つだけ → その席に bank[r] を配る(銀行の r は 0 になる)。Shortage は出さない。
  total > bank[r] かつ owed[s] > 0 の席が 2 つ以上 → 誰にも配らない。Shortage { resource: r, owed: total }
```

```
K-04 市場の交易の比率(席 s、渡す資源 r)
  s の建物のある頂点に Only(r) の市場があれば 2、Any の市場があれば 3、どちらもなければ 4
```

```
K-10 費用(自作)
  街道: salt 1, spice 1
  野営地: salt 1, spice 1, cloth 1, water 1
  宿場町: water 3, copper 2
  計画カード: cloth 1, water 1, copper 1
```

```
K-11 資源の組の書式
  "-" は空の組。それ以外は "名前=枚数" をカンマでつなぐ(空白なし)。名前は資源の名前、枚数は 1〜20。
  読むとき: 同じ資源が 2 回出る・枚数 0・名前の誤り・空白はエラー(コマンドが読めない)。順は自由。
  書くとき(Display): 資源の順、0 の資源は書かない。例: "salt=2,copper=1"
```

```
K-20 得点(席 s)
  public_vp = 野営地の数 × 1 + 宿場町の数 × 2 + (route = s なら 2)+ (garrison = s なら 2)
  vp = public_vp + (ready と fresh にある monument の数)
```

```
K-22 順位表(決着のとき)
  result: 勝利なら "<席>_win"(例 "p2_win")、手番の上限なら "timeout"
  metrics: vp_p1 … vp_pN(各席の vp、記念碑を含む)、public_vp_p1 … public_vp_pN、turns(turn の値)。名前と i64 の並び、この順
  ranking: 席の組の並び。勝利なら勝者だけの組が先頭。残りの席(timeout なら全席)を vp の降順に並べ、vp が等しい席は同じ組(組の中は席の順)
  Finished の ranking の文字列: 組を ">" で、組の中を "=" でつなぐ。例: "p2>p1=p4>p3"
  備考: 勝者より vp が多い・等しい席がいても(他人の手番に届いた席)、勝者が単独の 1 位
```

```
K-30 街道の長さ(席 s)
  s の街道の辺だけのグラフで、同じ辺を 2 度使わない道筋(辺の列 e1 … ek、隣り合う辺は頂点 x を共有する)の最大の k。
  ただし、道筋の途中の頂点 x(e_i と e_{i+1} が共有する頂点)に s 以外の建物があってはならない(端の頂点にはあってよい)。
  街道がなければ 0。求め方: 各辺から両方向に深さ優先探索(辺は 14 本以下)
```

```
K-31 隊商路の判定
  L[s] = 各席の街道の長さ(K-30)、M = max L。持ち主 h(なし可)。
  ① h があり、L[h] ≥ 5 かつ L[h] = M → h のまま(同点でも持ち続ける)
  ② それ以外で、M ≥ 5 かつ L[s] = M の席が 1 つだけ → その席(h から移る、または新しく得る)
  ③ それ以外 → 持ち主なし(脇に置く)
  備考: 街道を延ばした人が持ち主より長くなったときは ①が成り立たず ②で移る。分断で持ち主が負けて、残りが同点なら ③
```

```
K-32 守備隊の判定
  持ち主 h(なし可)、衛兵を使った席 s。
  guards[s] ≥ 3 かつ(h がない、または guards[s] > guards[h])→ s(s = h なら変わらない)
  衛兵の数は減らないので、それ以外では変わらない
```

```
K-33 街道がつながるか(席 s、辺 e = (x, y))
  端の頂点 x か y のどちらかについて: その頂点に s の建物がある、
  または(その頂点に他人の建物がなく、かつ e 以外の s の街道がその頂点に接している)
```

```
K-34 距離の規則(頂点 v)
  v に建物がなく、v と辺でつながる隣の頂点(2〜3 個)のどれにも建物がない
```

```
K-40 進行の乱数
  rng = Rng::new(seed)。状態に持つ。卓を作るとき K-42 で使い、その後はサイコロと K-43 だけで使う。
  サイコロ: a = rng.range(1, 6)、b = rng.range(1, 6)、sum = a + b
```

```
K-41 盤の生成(layout = random)
  g = Rng::new(seed ^ 0x9E3779B97F4A7C15)。状態に持たない(盤は Board に結果を持つ)。
  地形: 10 章の決まった盤の 19 枚の地形の並びを g.shuffle する。
  数字: 10 章の 18 枚の数字の並びを g.shuffle し、砂丘以外のタイルに h1 から順に置く。
  市場: 位置と種類は 10 章のまま(生成しない)。
  制約(6 と 8 を隣にしない等)はない(U-01)
```

```
K-42 計画カードの山札
  並び: guard × 12, paving × 2, plenty × 2, hoard × 2, monument × 5(この順)を rng.shuffle する(K-40 の rng)。先頭(添字 0)から引く
```

```
K-43 奪う札
  victim の手札を資源の順に 1 枚ずつ並べた列(例 salt=1,water=2 → [salt, water, water])の、rng.index(合計) 番目
```

```
K-50 盤の識別子
  タイルは軸座標 (q, r)(−2 ≤ q, r, q+r ≤ 2)。中心の格子座標は X = 2q + r、Y = 3r。
  とがった上の六角形の 6 つの角は、中心から (0,−2) (1,−1) (1,1) (0,2) (−1,1) (−1,−1)(北から時計回り)。
  頂点 = 角の格子座標の重なりを除いたもの(54 個)。(Y, X) の昇順に v1, v2, … と番号を振る。
  タイル = 中心の (Y, X) の昇順に h1 … h19。
  辺 = 各タイルの隣り合う角の組(72 本)。(小さい頂点の番号, 大きい頂点の番号) の昇順に e1 … e72。
  タイルの角の頂点の一覧は 10 章の表。コードではこの手順で表を作り、10 章の表と一致することをテストで確かめる
```

## 8. 乱数

| 使う場所 | 何を引くか | 範囲 |
|---|---|---|
| K-42(卓を作るとき) | 山札のシャッフル | — |
| R-030 | サイコロ a, b | 各 1〜6 |
| R-035(K-43) | 奪う札の位置 | 0..手札の合計 |
| K-41(卓を作るとき、別の系統) | 盤の地形と数字のシャッフル | — |

- 進行用の乱数は状態(`Game::rng`)に持つ。盤用は作るときだけ使い、持たない
- 台本から固定する方法: `setup` のシード、仕込みの `rig`(次の目)・`stack`(山札の先頭)・`grant`(資源)

## 9. 終了・勝敗

| 条件 | 結果のラベル | イベント |
|---|---|---|
| 手番の席の得点(記念碑を含む)が目標点以上(R-090) | `p2_win` など | `Revealed`(該当席)→ `Won` → `Finished` |
| 手番の上限(R-091) | `timeout` | `Revealed` → `Finished` |

決着の後のコマンドは `Ignored(GameOver)`。

**決着の形**: `Status::Finished` の結果のラベルは上の表のラベルだけ。各席の得点と手番は属性(`vp_p1`…・`public_vp_p1`…・`turns`)、順位は `ranked` で渡す(どれも `standings(&Game)`(K-22)から作る)。`Finished` イベントの `ranking` にも文字列で出す。

## 10. データ表

**資源と地形**

| 資源 | 名前 | 地形 | 識別子 | 枚数(盤) |
|---|---|---|---|---|
| 塩 | `salt` | 塩田 | `SaltPan` | 4 |
| 香料 | `spice` | 香木林 | `Grove` | 4 |
| 布 | `cloth` | 機織り村 | `Weavers` | 3 |
| 水 | `water` | オアシス | `Oasis` | 4 |
| 銅 | `copper` | 銅山 | `Mine` | 3 |
| — | — | 砂丘 | `Dunes` | 1 |

**決まった盤**(`layout = fixed`)。列は上から 3・4・5・4・3 枚。

```
        h1 銅10   h2 織 3   h3 塩 9
    h4 泉12   h5 香 6   h6 織 4   h7 香10
h8 泉 9   h9 塩11  h10 砂--  h11 銅 5  h12 塩 8
   h13 塩 8  h14 銅 5  h15 泉 4  h16 織 9
       h17 香 5  h18 泉 6  h19 香 2
```

| タイル | 軸座標 (q, r) | 地形 | 数字 | 角の頂点(北から時計回り) |
|---|---|---|---|---|
| h1 | (0,−2) | 銅 | 10 | v1 v5 v9 v13 v8 v4 |
| h2 | (1,−2) | 織 | 3 | v2 v6 v10 v14 v9 v5 |
| h3 | (2,−2) | 塩 | 9 | v3 v7 v11 v15 v10 v6 |
| h4 | (−1,−1) | 泉 | 12 | v8 v13 v18 v23 v17 v12 |
| h5 | (0,−1) | 香 | 6 | v9 v14 v19 v24 v18 v13 |
| h6 | (1,−1) | 織 | 4 | v10 v15 v20 v25 v19 v14 |
| h7 | (2,−1) | 香 | 10 | v11 v16 v21 v26 v20 v15 |
| h8 | (−2,0) | 泉 | 9 | v17 v23 v29 v34 v28 v22 |
| h9 | (−1,0) | 塩 | 11 | v18 v24 v30 v35 v29 v23 |
| h10 | (0,0) | 砂 | — | v19 v25 v31 v36 v30 v24 |
| h11 | (1,0) | 銅 | 5 | v20 v26 v32 v37 v31 v25 |
| h12 | (2,0) | 塩 | 8 | v21 v27 v33 v38 v32 v26 |
| h13 | (−2,1) | 塩 | 8 | v29 v35 v40 v44 v39 v34 |
| h14 | (−1,1) | 銅 | 5 | v30 v36 v41 v45 v40 v35 |
| h15 | (0,1) | 泉 | 4 | v31 v37 v42 v46 v41 v36 |
| h16 | (1,1) | 織 | 9 | v32 v38 v43 v47 v42 v37 |
| h17 | (−2,2) | 香 | 5 | v40 v45 v49 v52 v48 v44 |
| h18 | (−1,2) | 泉 | 6 | v41 v46 v50 v53 v49 v45 |
| h19 | (0,2) | 香 | 2 | v42 v47 v51 v54 v50 v46 |

- 数字の並び(K-41 で使う、h1 から砂丘を飛ばした順): 10, 3, 9, 12, 6, 4, 10, 9, 11, 5, 8, 8, 5, 4, 9, 5, 6, 2
- 地形の並び(K-41 で使う、h1 から): 銅 織 塩 泉 香 織 香 泉 塩 砂 銅 塩 塩 銅 泉 織 香 泉 香
- 頂点の行(K-50 の Y ごと): v1–v3 / v4–v7 / v8–v11 / v12–v16 / v17–v21 / v22–v27 / v28–v33 / v34–v38 / v39–v43 / v44–v47 / v48–v51 / v52–v54
- 外周の辺は 30 本(タイル1枚だけに属する辺)

**市場**(位置と種類は `layout` によらず同じ)

| 辺 | 頂点 | 市場 |
|---|---|---|
| e1 | v1, v4 | `copper` 2:1 |
| e5 | v3, v6 | `salt` 2:1 |
| e23 | v16, v21 | 3:1 |
| e49 | v33, v38 | `spice` 2:1 |
| e72 | v51, v54 | `cloth` 2:1 |
| e68 | v49, v52 | 3:1 |
| e55 | v39, v44 | `water` 2:1 |
| e24 | v17, v22 | 3:1 |

**駒・山札・銀行**

| 項目 | 数 |
|---|---|
| 1 人の駒 | 街道 14・野営地 5・宿場町 4 |
| 銀行 | 資源ごとに 20 枚(計 100) |
| 計画カード | guard 12・paving 2・plenty 2・hoard 2・monument 5(計 23) |
| 称号の条件 | 隊商路は街道の長さ 5 以上、守備隊は衛兵 3 枚以上。各 2 点 |
| 7 の捨て札 | 手札 8 枚以上で、半分(切り捨て) |
| 申し出の上限 | 1 手番 3 回 |

**`show` の書式**。審判の例:

```
手番 12 p3(Main)  砂嵐 h5  銀行 salt=14,spice=15,cloth=18,water=12,copper=16  山札 17
盤:
        h1 銅10   h2 織 3   h3 塩 9
    …(10 章の地図。砂嵐のタイルに * を付ける)
建物: v9 p1営 / v14 p2宿 / …(頂点の順)
街道:   p1 e12 e13 e20 / p2 …(席ごと、辺の順)
p1  4点(公開 4)  手札 salt=2,water=1(3枚)  計画 guard(使える)/ monument(今の手番)  衛兵 1  街道 3
p2  …
称号: 隊商路 なし / 守備隊 なし
```

観戦者は手札・計画カードを枚数だけ、得点を公開の得点だけ出す。席の視点は自分の行だけ審判と同じ。

## 11. 不変条件

`Fuzz` の `check` で、毎コマンドの後に確かめる。

| # | 不変条件 | 関係するルール |
|---|---|---|
| I-01 | 資源の保存: 資源ごとに 銀行 + Σ 手札 = 20 | R-032 R-033 R-035 R-050〜R-053 R-062 R-065 R-074 R-075 R-100 |
| I-02 | 計画カードの保存: 山札 + Σ(ready + fresh)+ Σ guards + 使った paving・plenty・hoard の数 = 23。種類ごとの枚数も 10 章の数 | R-053 R-071〜R-075 |
| I-03 | 駒: 各席の盤の街道 ≤ 14、野営地 ≤ 5、宿場町 ≤ 4 | R-050〜R-052 |
| I-04 | 距離の規則: 建物のある頂点どうしが隣り合わない | R-020 R-050 |
| I-05 | 街道のつながり: 各席の街道の連結成分は、その席の建物を 1 つ以上含む | R-021 R-051 R-073 |
| I-06 | 称号: 隊商路の持ち主がいれば、その街道の長さは 5 以上で最長(同点可)。いなければ、5 以上で単独最長の席はいない(K-31 は今の状態に何度かけても同じ結果になる)。守備隊の持ち主がいれば衛兵 3 枚以上で誰よりも少なくない。いなければ全席が 3 枚未満 | R-031 K-31 K-32 |
| I-07 | 得点: 公開の得点が K-20 の式と一致する。決着していないなら、手番の席の vp < target | R-090 |
| I-08 | 局面: `Discard` の pending は空でなく、各席の owed ≤ 手札。`Trade` の申し出の give ⊆ 手番の席の手札。`FreeTrails` の left は 1〜2。`plan_played` が真なら手番中に使った計画カードがある | R-030 R-033 R-060 R-072 |
| I-09 | 待つ席: `Status::AwaitingInput` ⇔ `waiting_for` が空でない ⇔ `Over` でない。`Setup` では1席、`Discard` では pending、`Trade` では手番の席と Pending の席 | R-095 |
| I-10 | 見え方: 観戦者の `View` の `Debug` 表記に、手札の種類・計画カードの種類・山札の並び・記念碑の数(決着の前)が出ない。席の `View` は自分以外の席について観戦者と同じ | R-096 |
| I-11 | 砂嵐は1つのタイルにだけいる。盤(`Board`)は卓を作った後に変わらない | R-035 R-010 |
| I-12 | 決着: `Over` のラベルが `p<n>_win` か `timeout`。`standings` の ranking に全席が1回ずつ現れ、勝者は単独の先頭で vp ≥ target、残りは vp の降順。`Finished` イベントの文字列と一致する | R-090 R-091 K-22 |
| I-13 | 手番: `turn` は初期配置の間 0、その後 1 以上で `max_turns`(> 0 のとき)以下。`fresh` は手番の席以外は空 | R-080 R-081 |

**`Fuzz` のコマンド生成**(遊び手): `waiting_for(state)` から 1 席を無作為に選び(複数を待つときの順序を散らす)、**`view(state, Some(Role::Seat(me)))` と `choices(&view, me)` だけ**を見て選ぶ。

- 重み: 建設(camp・town・trail)は選べれば 40、buy 10、計画カード 10、bank 10、offer 5(give と get を手札と無作為の資源から1〜2枚ずつ組む)、pass 15。答えは accept 30・reject 70。deal は受けた席があれば 80。discard・plenty は手札・銀行から無作為に組む
- 無効な操作 5%(席・コマンド・番号を無作為に選ぶ。`Ignored` を起こすため)。仕込みは 1%
- `setup` は最初の 1 手だけ 50%(人数 2〜4、レイアウト fixed/random、target 10、max_turns 200)
- 人数ごと(2・3・4 人)× 50 シード、各 20,000 手まで。`Fuzz::no_steps`

**テスト(`Fuzz` の外)**

- 捨て札の順: 3 席が 8 枚以上の局面で 7 を出し、`discard` を 6 通りの順で入れ、最後の状態が同じこと
- K-30: 小さな街道の形(一本道・Y 字・輪・分断された街道・他人の野営地で切れた輪)の表で期待値
- K-31: 持ち主の同点・分断で失う・同点で脇に置く・脇から単独最長が取る、の表
- K-50: 頂点 54・辺 72・外周 30、10 章のタイルの角の表と一致
- K-41: 同じシードで同じ盤、違う操作列でも盤が同じ

## 12. 受け入れ台本

初期配置は `def` にまとめる(`build.scn` などの冒頭)。

| 台本 | 確かめるルール | 操作の要約 | 期待する結果 |
|---|---|---|---|
| `setup.scn` | R-010 R-020 R-021 K-01 K-02 | 4 人の初期配置を折り返しの順で置く。順でない席・距離の規則・離れた街道を混ぜる | `NotYourTurn` `TooClose` `NotConnected`、2 巡目の `StartingResources`、`TurnStarted { turn: 1, seat: p1 }` |
| `produce.scn` | R-030 R-032 | `rig` で数字を出し、野営地と宿場町の生産 | `Produced` が席の順。宿場町は 2 枚 |
| `shortage.scn` | K-03 | `grant` で銀行を減らし、2 席が受け取る数字/1 席だけの数字を出す | 前者は `Shortage`、後者は残り全部を受け取る |
| `storm.scn` | R-030 R-033 R-035 | 3 席が 8 枚以上で 7。席の順と逆に `discard` し、砂嵐で 1 枚奪う | `DiscardRequired` 3 回、`Discarded`、`StormMoved`、`Stole` |
| `storm_none.scn` | R-035 | 奪える相手がいないタイル・手札のない相手 | `BadVictim`、`none` で動かすだけ |
| `build.scn` | R-050〜R-053 | 街道・野営地・宿場町・計画カード。費用不足・駒切れ・つながらない場所 | `NotEnough` `NoPieces` `NotConnected` `NotYourCamp` |
| `trade.scn` | R-060〜R-064 | 申し出 → 2 席が受け 1 席が断る → 1 人と成立。取り下げ。全員の拒否。4 回目の申し出 | `Traded`、`OfferClosed { withdrawn }`、`OfferClosed { all_rejected }`、`TooManyOffers` |
| `market.scn` | R-065 K-04 | 市場なし 4:1、3:1 の市場、2:1 の市場(その資源だけ) | 比率が変わる。2:1 の市場で別の資源は 4:1 |
| `plans.scn` | R-071〜R-075 R-053 | `stack` で山札を並べ、買った手番に使えない → 次の手番に衛兵(サイコロの前)・敷石・豊作・買い占め。1 手番 2 枚目 | `NoCard`、`AlreadyPlayed`、`Hoarded` の 0 枚の席 |
| `route.scn` | K-30 K-31 R-031 | 5 本で取る → 他の席が 6 本で奪う → 野営地で分断され同点 → 持ち主が持ち続ける / 失って同点なら脇に置く | `TitleChanged` が4種の遷移 |
| `garrison.scn` | K-32 | 衛兵 3 枚で取る、同数では奪えない、多くで奪う | `TitleChanged { Garrison }` |
| `win.scn` | R-090 | 記念碑を買ったその手番で目標点 | `Revealed`、`Won`、`Finished { p2_win, … }` |
| `win_later.scn` | R-090 R-081 | 他人の手番に隊商路が移って目標点に届く → 自分の手番の始めに勝つ | 届いた手番では勝たず、`TurnStarted` の直後に `Won` |
| `timeout.scn` | R-091 K-22 | `max_turns 3` で全員が pass。得点の同点がある | `Finished { timeout, "p1=p2>p3" }` のような同順位 |
| `ignored.scn` | 4 章 | 残りの無効な操作を一通り | 各理由の `Ignored` |
| `secret.scn` / `watch_secret.scn` / `p1_secret.scn` / `p3_secret.scn` / `p4_secret.scn` | R-096 | 奪い・計画カードの購入を、審判・観戦者・席の視点で(`#!as`) | 観戦者は奪った札・買った札が伏せられる。p3 は自分が奪われた札だけ見える |
| `p4_outside.scn` | R-096 | 2 人の卓を人数の外の p4 から見る | `show` は「その席はない」 |
| `watch_play.scn` / `p1_play.scn` / `p4_play.scn` | R-096 | `play.scn` と同じ操作列(仕込みなし)を観戦者・席の視点で | 伏せるべき値がどの行にも出ない(`tests/view.rs`) |
| `random_board.scn` | K-41 | `setup` で random、`show` | 盤がシードで決まる(期待ログで固定) |
| `play.scn` | 全体 | 遊び手(4 人)の操作列を `FuzzRun::scenario` で書き出したもの(勝利まで)。期待ログは `--format brief` | 決着まで通る |

## 13. 決めたこと

| # | 内容 | 決定 |
|---|---|---|
| U-01 | 無作為な盤に制約(出やすい目どうしを隣にしない・同じ数字を隣にしない)を入れない | 入れない(ルールの構造を増やさない) |
| U-02 | 申し出は手番の席だけ。手番でない席からの申し出・逆提案は入れない | 入れない |
| U-03 | 最初の人は p1 に固定(サイコロで決めない) | 固定(席の名前を回せば同じ) |
| U-04 | 1 手番の申し出は 3 回まで | 3 回 |
| U-05 | 奪える相手は「手札が 1 枚以上ある」席に限る | 限る(何も起きない選択肢を減らす) |
| U-06 | 敷石で置ける辺がなくなったら、残りを捨てて元の局面へ戻る | 戻る |
| U-07 | 決着の形 | `Status::Finished` の結果のラベル(`p2_win` / `timeout`)・属性(各席の得点・手番)・順位 |
| U-08 | 複数の席を待つときの入力待ちの形 | `Status::awaiting_from`(`waiting_for` と同じ席) |
| U-09 | 遊び手が決着に届くか | 届く |
| U-10 | 遊び手と画面 | 建設を優先する遊び手 `bot::Builder` を置く。画面は p1 が人・ほかは遊び手、人数は起動の引数 |
