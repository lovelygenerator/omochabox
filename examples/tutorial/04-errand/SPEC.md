# 森のおつかい 仕様

チュートリアル第4回(シーンのあるゲーム・行動駆動)の題材 / クレート: `tutorial-errand` / ルール集合の名前(CLI): `errand`(全体)・`battle`(戦闘だけ)
最終更新: 2026-12-05 / 状態: 実装済み

## 1. 概要

- **一言で**: 村の長老に頼まれ、森の奥のヌシを倒して薬草を持ち帰る小さな RPG。村・森・戦闘の3つのシーンがある
- **このチュートリアルで見せること**: **シーンをどこで分けるか**。3つのシーンを、それぞれ別のやり方で書いて比べる(1.3)
  - 村 = **局面の列挙**(全体のルール集合の中で `Phase::Town` として書く)
  - 森 = **関数に切り出す**(地図と移動を `field.rs` の純粋関数にし、全体のルールから呼ぶ)
  - 戦闘 = **ルール集合を入れ子にする**(`battle.rs` に別の `#[rules]` を置き、単独で台本・テスト・`Fuzz` ができる。全体のルールから委譲する)
  - さらに、**似ているが少し違うシーン**(通常戦とヌシ戦)を分けずにまとめる例を入れる(1.4)
- **時間の進め方**: 行動駆動(1コマンド = 1手。`on_step` を持たない)。戦闘は1コマンド = 1ターン(自分の行動の後に敵が行動する)
- **プレイヤー**: 1人。何も伏せない

5つの問い:

| 問い | 答え |
|---|---|
| 状態は何か | シーン(局面)・勇者(HP・お金・薬・剣)・頼まれ事の進み・森の中の位置・ヌシを倒したか・歩数・乱数。戦闘中は戦闘の状態(敵・ターン) |
| 誰がいつ操作するか | 1人が、いつでも1手 |
| 時間はどう進むか | 行動駆動。ステップを使わない(`Fuzz::no_steps`)。時計は森を歩いた歩数(`#[rule(clock)]`) |
| 誰に何が見えないか | なし |
| どう終わるか | 薬草を長老に渡したら `clear`、戦闘で HP が 0 になったら `gameover`。属性に歩数・戦った回数・お金 |

### 1.1 完成の定義

- [x] `clear` と `gameover` のどちらにも台本で到達できる
- [x] 全コマンド・`Ignored` の全理由(全体・戦闘の両方)が台本か `Fuzz` で1回以上出る(`Coverage`)
- [x] 戦闘のルール集合を、**全体と別に**台本(`scenarios/battle/`)・`Fuzz` で確かめられる
- [x] 開始局面 `forest`・`boss` から台本を始められる(`#!from`)
- [x] 不変条件(11 章)を `Fuzz` が確かめ、`cargo test` が通る
- [x] 遊び手(買い物 → 稼ぐ → ヌシ)を 100 シード流し、結果の分布を `Tally` で出せる
- [x] 同じ台本を、ルールのクレートを変えずに画面(Macroquad)で再生できる(シーンごとに画面が切り替わる)
- [x] 3つの分け方の比べ(行数・共有する状態・単独のテストのしやすさ・取り込みの手間)を記録する

### 1.2 流れ

```mermaid
stateDiagram-v2
  [*] --> Ready
  Ready --> Town: start
  Town --> Field: go_out
  Field --> Town: 村の入口へ歩く
  Field --> Battle: 草むらで出会う / ヌシのマス
  Battle --> Field: 勝つ / 逃げる
  Battle --> Finished: 負ける(gameover)
  Town --> Finished: 薬草を渡す(clear)
  Finished --> [*]
```

### 1.3 シーンの分け方(この回の主題)

| シーン | 分け方 | 状態の置き場 | コマンド | 単独で台本・テスト | 選んだ理由 |
|---|---|---|---|---|---|
| 村 | 局面の列挙 | 全体の状態(`Phase::Town`)。村だけの状態はない | `talk` `buy` `rest` `go_out` | できない(全体の台本で確かめる) | 村だけの状態がなく、コマンドが全体の状態(お金・薬・頼まれ事)を直接変える。分けると受け渡しだけが増える |
| 森 | 関数に切り出す | 全体の状態(`Phase::Field { at }`)。地図は `field.rs` の定数 | `walk` `potion` | 関数の単体テストはできる。台本は全体で | 地図の読み方・移動の判定は全体の状態に依らない純粋な計算。ルール集合にするほどコマンドがない |
| 戦闘 | ルール集合を入れ子 | 戦闘の状態(`battle::Battle`)を `Phase::Battle(..)` に持つ | 子: `attack` `defend` `potion` `run`(親は同じ名前で委譲) | できる(`battle` のルール集合で台本・`Fuzz`・計測) | 戦闘は閉じた小さなゲーム(始まり・ターン・決着がある)。数値の調整を戦闘だけで回したい |

### 1.4 似たシーンをまとめる(通常戦とヌシ戦)

通常戦とヌシ戦は、ターンの流れ(勇者の行動 → 決着の確認 → 敵の行動 → 決着の確認)が同じで、敵の振る舞いと少しの値が違う。**1つの戦闘のルール集合にまとめ、差分を2か所に閉じ込める**:

| 差分 | 置き場 | 例 |
|---|---|---|
| 値で書ける違い | 敵の定義の表(`FoeDef`。10 章) | 強さ・お金・逃げられるか(`can_run`)・倒すと薬草か(`herb`) |
| 振る舞いの違い | 敵の行動を決める関数 `foe_action(&Battle) -> FoeAction`(B-014) | 通常の敵は攻撃だけ。ヌシは3ターンごとに溜め、次のターンに2倍の攻撃。HP が半分を切ると怒る(攻撃 +3) |

ルールの中に `if foe == Boss` を書かない(値は表から、振る舞いは `foe_action` から読む)。ヌシ戦を別のルール集合として写す案は採らない: ターンの流れを2か所で直すことになり、不変条件のテスト・`Fuzz`・台本も2組になる。

分け方の判断基準: **シーンの間で共有する状態の多さ**(多いほど分けると受け渡しが増える)・**単独で台本とテストをしたいか**・**コマンドの数**。戦闘を入れ子にした費用(勇者の HP・薬・乱数を出入りのたびに受け渡す、親が子のコマンドを同じ名前で並べ直す)は 13 章の U-02。

## 2. 用語集

| 日本語 | 識別子 | 説明 |
|---|---|---|
| 局面(シーン) | `Phase` | `Ready` / `Town` / `Field { at }` / `Battle(Battle)` / `Finished(End)` |
| 勇者 | `Hero` | HP(最大 30)・お金・薬の数(最大 3)・剣を持つか |
| 頼まれ事 | `Quest` | `NotAsked` / `Asked` / `HaveHerb`(ヌシを倒した)/ `Done` |
| 森 | `field::MAP` / `W` = 7, `H` = 5 | 壁 `#`・草むら `.`・村の入口 `T`・ヌシ `B` |
| 出会い | `Event::Encountered` | 草むらへ歩くと 1/8 で敵と出会う |
| 敵 | `Foe` / `FoeDef` | `Slime` / `Wolf` / `Boss`(ヌシ)。強さ・逃げられるか・薬草かはデータ(10 章) |
| 敵の行動 | `FoeAction` / `foe_action` | `Attack`(攻撃)/ `Charge`(力をためる)/ `Smash`(ためた2倍の攻撃)。通常の敵は `Attack` だけ |
| 溜め・怒り | `Battle::charged` / `Battle::angry` | ヌシだけが使う。怒ると攻撃 +3(戦闘の終わりまで) |
| 戦闘 | `battle::Battle` / `battle::rules` | 入れ子のルール集合。勇者の写し・敵・乱数を持つ |
| 歩数 | `steps` | 森を歩いた数。時計(`#[rule(clock)]`) |

## 3. 状態

```rust
// 全体(lib の errand.rs)
struct Errand {
    phase: Phase,      // Ready / Town / Field { at } / Battle(Battle) / Finished(End)
    hero: Hero,        // hp, gold, potions, sword
    quest: Quest,
    steps: u32,        // 森を歩いた数(時計)
    battles: u32,      // 戦った回数(決着の属性)
    rng: Option<Rng>,  // 戦闘中は Battle が持つ(None)
}

// 戦闘(battle.rs。単独でも使う)
struct Battle {
    phase: BattlePhase, // Ready / Fighting / Over(BattleEnd)
    hero: Hero,         // 始まるときの写し。終わると親に戻す
    foe: Foe,
    foe_hp: u16,
    turn: u32,          // 敵が行動した回数
    charged: bool,      // 力をためた(次の敵の行動が Smash)
    angry: bool,        // 怒った(攻撃 +3)
    rng: Rng,
}
```

| 項目 | 型 | 初期値 | 範囲・制約 |
|---|---|---|---|
| `hero.hp` | `u16` | 30 | 0〜30 |
| `hero.gold` | `u16` | 10 | 0〜999(上限で止める) |
| `hero.potions` | `u8` | 1 | 0〜3 |
| `hero.sword` | `bool` | `false` | — |
| `quest` | `Quest` | `NotAsked` | — |
| `steps` | `u32` | 0 | — |

**乱数の受け渡し**: 全体の乱数は戦闘が始まるときに `Battle` へ移し(`rng: None`)、終わると戻す。乱数を2つに分けない(どちらの側で引いても1本の列になる)。

**初期状態**: `Default` は `Ready`。`start <seed>` で `Town` にする。

## 4. コマンド

### 4.1 全体(`errand`)

| コマンド | 引数 | 受け付ける局面 | 効果 | 無効のとき |
|---|---|---|---|---|
| `start` | `seed: u64` | `Ready` | R-001 | `AlreadyStarted` / `Finished` |
| `talk` | — | `Town` | R-010 | `NotStarted` / `Finished` / `NotHere` |
| `buy` | `item: Item`(`potion` / `sword`) | `Town` | R-011 | `NotHere` / `NoGold` / `BagFull` / `HaveSword` |
| `rest` | — | `Town` | R-012 | `NotHere` / `NoGold` / `FullHp` |
| `go_out` | — | `Town` | R-013 | `NotHere` |
| `walk` | `dir: Dir`(`up` / `down` / `left` / `right`。別名 `u` / `d` / `l` / `r`) | `Field` | R-020 | `NotHere` / `Wall` |
| `potion` | — | `Field`・`Battle` | 森: R-022 / 戦闘: 子の `potion` | `NotHere` / `NoPotion` / `FullHp` |
| `attack` / `defend` / `run` | — | `Battle` | 子の同名のコマンド(R-030) | `NotHere` |

局面ごとの共通の無効: `Ready` では `NotStarted`、`Finished` では `Finished`(どのコマンドも)。

### 4.2 戦闘(`battle`。単独で使うとき)

| コマンド | 引数 | 受け付ける局面 | 効果 | 無効のとき |
|---|---|---|---|---|
| `begin` | `foe: Foe, hp: u16, potions: u8, sword: bool, seed: u64` | `Ready` | B-001(仕込み `staging`。親は使わない) | `AlreadyBegun` |
| `attack` | — | `Fighting` | B-010 | `NotFighting` |
| `defend` | — | `Fighting` | B-011 | `NotFighting` |
| `potion` | — | `Fighting` | B-012 | `NotFighting` / `NoPotion` / `FullHp` |
| `run` | — | `Fighting` | B-013 | `NotFighting` / `CannotRun` |

| 理由(全体) | 意味 |
|---|---|
| `NotStarted` / `AlreadyStarted` / `Finished` | 始める前・2回目の `start`・決着の後 |
| `NotHere` | そのシーンにないコマンド |
| `NoGold` / `BagFull` / `HaveSword` / `FullHp` | お金が足りない・薬が3つ・剣はもう持っている・HP が満タン |
| `Wall` | 壁か森の外へ歩こうとした |
| `NoPotion` | 薬がない |

| 理由(戦闘) | 意味 |
|---|---|
| `AlreadyBegun` / `NotFighting` | 2回目の `begin`・始まる前か決着の後 |
| `NoPotion` / `FullHp` | 薬がない・HP が満タン |
| `CannotRun` | ヌシからは逃げられない |

戦闘の中で無効になったコマンドは、親のイベントでは `Battle(Ignored { .. })` として出る(親は理由を言い換えない)。

## 5. ルール

```
R-001 始める
  いつ: start
  結果: rng = Rng::new(seed)。局面を Town に。Started { seed }

R-010 話す(長老)
  いつ: talk(Town)
  結果: quest が NotAsked → Asked、Talked { line: Request }
        Asked → Talked { line: Remind }
        HaveHerb → Done、Talked { line: Thanks }、決着(R-060。clear)

R-011 買う
  いつ: buy item(Town)
  条件と結果: potion は 8G、薬が 3 未満。sword は 25G、まだ持っていない。お金を払い Bought { item, gold }

R-012 宿で休む
  いつ: rest(Town)
  条件: お金が 6G 以上、HP が満タンでない
  結果: 6G 払い HP を満タンに。Rested

R-013 森へ出る
  いつ: go_out(Town)
  結果: 局面を Field { at: (2,1) }(入口の1つ上)に。WentOut

R-020 歩く
  いつ: walk dir(Field)
  条件: 行き先が森の中で壁でない(field::step が決める)
  結果: 位置を動かし steps + 1。Walked { to }。続けて行き先で次を順に調べる
        - 入口 T → 局面を Town に。CameHome(入口のマスへ戻る手は「村に入る」)
        - ヌシのマス B で、まだ倒していない → ヌシとの戦闘(R-030)
        - 草むらで、rng.below(8) == 0 → 敵と出会う(R-030)。y ≥ 3 なら Wolf、それ以外は Slime
  注: 入口のマスそのものには立たない(踏むと村に入る)。森に出た直後の位置は入口の1つ上 (2,1)

R-022 森で薬を飲む
  いつ: potion(Field)
  条件: 薬が 1 以上、HP が満タンでない
  結果: 薬 −1、HP +15(上限 30)。Drank { hp }

R-030 戦闘に入る
  いつ: R-020 から
  結果: battles + 1。全体の rng を取り出し、Battle::new(hero, foe, rng) を局面に置く。Encountered { foe }
  以後 attack / defend / potion / run は battle::rules の同名のコマンドに委譲し、子のイベントを Battle(..) に包んで出す

R-031 戦闘が終わる
  いつ: 委譲した子のコマンドの後、子の局面が Over になったとき
  結果: 子の勇者の写しを hero に戻し、rng を戻す
        Won { gold } → お金を足す。敵がヌシなら quest を HaveHerb に。局面を Field { at: 元の位置 }
        Fled → 局面を Field { at: 元の位置 }
        Lost → 決着(R-060。gameover)
        BattleEnded { result } を出す

R-060 決着
  いつ: R-010(薬草を渡した)・R-031(負けた)
  結果: 局面を Finished に。Finished { result }
```

戦闘(`battle.rs`):

```
B-001 始める(仕込み)
  いつ: begin foe hp potions sword seed
  結果: Battle::new(..) と同じ状態。Begun { foe }

B-010 攻撃
  結果: 敵へ K-01 のダメージ。Hit { by: Hero, damage }。敵の HP が 0 → B-020(勝ち)
        生きていれば敵の行動(B-015)

B-011 防御
  結果: このターンの敵のダメージを半分(切り捨て)にする。Defended。敵の行動(B-015)

B-012 薬
  条件: 薬が 1 以上、HP が満タンでない
  結果: 薬 −1、HP +15。Drank { hp }。敵の行動(B-015)

B-013 逃げる
  条件: 敵がヌシでない
  結果: rng.below(2) == 0 なら逃げる(B-020。Fled)。失敗なら RunFailed。敵の行動(B-015)

B-014 敵の行動を決める(foe_action。純粋関数)
  charged なら Smash。そうでなく、敵の定義が溜めを使う(charges)なら turn % 3 == 2 のとき Charge。それ以外は Attack

B-015 敵の行動
  結果: foe_action の結果で
        Attack → 勇者へ K-02 のダメージ(防御なら半分)。Hit { by: Foe, damage }
        Charge → charged = true。Charged(ダメージなし)
        Smash  → charged = false。K-02 の2倍のダメージ(防御なら半分)。Hit { by: Foe, damage }
        HP が 0 → B-020(負け)。turn + 1

B-016 怒る
  いつ: 勇者の攻撃(B-010)の後、敵が生きているとき
  条件: 敵の定義が怒る(enrages)、まだ怒っていない、敵の HP が最大の半分以下
  結果: angry = true。Enraged

B-020 決着
  結果: 局面を Over(Won { gold } / Fled / Lost) に。Ended { end }
```

### 5.1 ステップ

`on_step` は持たない(全体も戦闘も)。台本の `step` は何も変えない。時計は全体の `steps`(森の歩数)。

### 5.2 解決の順序

- 歩いた後の調べは「入口 → ヌシ → 出会い」の順(ヌシのマスでは出会いの乱数を引かない)
- 戦闘の1ターンは「勇者の行動 → 決着の確認 → 敵の行動 → 決着の確認」

## 6. イベント

全体(`Event`):

| イベント | 中身 | 出るルール |
|---|---|---|
| `Started` | `seed` | R-001 |
| `Talked` | `line: Line`(`Request` / `Remind` / `Thanks`) | R-010 |
| `Bought` | `item, gold`(残り) | R-011 |
| `Rested` | — | R-012 |
| `WentOut` / `CameHome` | — | R-013・R-020 |
| `Walked` | `to: Pos` | R-020 |
| `Drank` | `hp` | R-022 |
| `Encountered` | `foe` | R-030 |
| `Battle` | `battle::Event`(子のイベントをそのまま包む) | R-030 |
| `BattleEnded` | `result: BattleEnd` | R-031 |
| `Finished` | `result: End` | R-060 |
| `Ignored` | `reason` | 4 章 |

戦闘(`battle::Event`): `Begun { foe }` / `Hit { by: Side, damage }` / `Defended` / `Drank { hp }` / `RunFailed` / `Charged` / `Enraged` / `Ended { end }` / `Ignored { reason }`。

細かい出来事(`Narrate::minor`): `Walked`(長い台本は `#!quiet` で歩く行を省く)。

## 7. 計算式

```
K-01 勇者の攻撃: max(1, 攻撃 − 敵の守り) + rng.below(3)。攻撃は 6、剣があれば 10
K-02 敵の攻撃: max(1, 敵の攻撃 + 怒り − 2) + rng.below(3)。怒りは 3(怒っていなければ 0)。
     Smash はこの2倍。防御したターンは最後に半分(切り捨て。0 もありうる)
```

## 8. 乱数

| 使う場所 | 何を引くか | 範囲 |
|---|---|---|
| R-020 | 出会うか | `rng.below(8) == 0` |
| B-010・B-015 | ダメージの揺れ | `rng.below(3)` |
| B-013 | 逃げられるか | `rng.below(2) == 0` |

- 乱数は1本(3 章)。全体と戦闘の両方に `Reseed` を実装し、先読みの遊び手が未来を見ないようにする

## 9. 終了・勝敗

| 条件 | 結果(`Status`) | 属性 |
|---|---|---|
| 薬草を長老に渡した | `clear` | `steps`・`battles`・`gold` |
| 戦闘で HP が 0 | `gameover` | `steps`・`battles`・`foe`(負けた相手) |

`Ready` と `Town`・`Field`・`Battle` は `Status::awaiting()`(行動駆動なので、決着まで入力を待つ)。

戦闘のルール集合の `Status`: `Ready` / `Fighting` は `awaiting()`、`Over` は `won` / `fled` / `lost`(属性 `turns`・`hp`)。

## 10. データ表

森(`field::MAP`。上が奥。x は左から 0〜6、y は下から 0〜4):

```
y=4  # . . . B . #
y=3  # . # # . . #
y=2  # . . . . # #
y=1  # # . # . . #
y=0  # # T . . # #
```

| 敵 | HP | 攻撃 | 守り | お金 | 逃げられる | 溜め | 怒る | 薬草 | 出る場所 |
|---|---|---|---|---|---|---|---|---|---|
| `Slime` | 8 | 4 | 1 | 4 | ○ | | | | 草むら(y ≤ 2) |
| `Wolf` | 14 | 7 | 2 | 9 | ○ | | | | 草むら(y ≥ 3) |
| `Boss` | 40 | 9 | 3 | 0 | | ○ | ○ | ○ | `B` のマス(倒すまで) |

| 品・店 | 値段 | 効果 |
|---|---|---|
| `potion` | 8G | HP +15(3つまで持てる) |
| `sword` | 25G | 攻撃 6 → 10 |
| 宿 | 6G | HP 満タン |

## 11. 不変条件

| # | 不変条件 | 関係するルール |
|---|---|---|
| I-01 | HP は 0〜30、薬は 0〜3。HP が 0 なのは `Finished(GameOver)` のときだけ | R-022・R-031・B-015 |
| I-02 | `Field { at }` の位置は森の中の草むらかヌシのマス(壁・入口ではない) | R-020 |
| I-03 | `Battle` の局面 ⇔ 全体の `rng` が `None`。戦闘の勇者の写しは戦闘の外の勇者と同じお金・剣(戦闘中にお金と剣は変わらない) | R-030・R-031 |
| I-04 | `quest` は `NotAsked → Asked → HaveHerb → Done` の順にしか進まない(頼まれる前にヌシを倒すと `Asked` を飛ばす)。`HaveHerb` 以降はヌシのマスで戦闘にならない | R-010・R-031 |
| I-05 | `Finished(Clear)` ⇔ `quest == Done` | R-060 |
| I-06 | ステップ・決着の後のコマンドは状態を変えない(`check_op`) | 5.1・4 章 |

戦闘(単独): B-I1 HP は 0〜30・敵の HP は 0〜最大、B-I2 `Over` の後は変わらない、B-I3 勇者の HP が 0 ⇔ `Over(Lost)`、B-I4 `charged` は溜めを使う敵だけ・`angry` は怒る敵で HP が半分以下のときだけ。

`Fuzz` のコマンド生成: 全体は `Fixed::new([start])` の後、シーンに合うコマンドを多めに(合わないものも混ぜて `NotHere` を出す)。戦闘は `Fixed::new([begin])` の後に4つのコマンド。

## 12. 受け入れ台本

| 台本 | 確かめるルール | 操作の要約 | 期待する結果 |
|---|---|---|---|
| `town.scn` | R-010〜R-013 | 頼まれる・薬と剣を買う(お金が足りない)・宿 | `Talked`・`Bought`・`Ignored(NoGold)` |
| `field.scn` | R-020・R-022 | 森を歩く・壁・村へ戻る・森で薬 | `Walked`・`Ignored(Wall)`・`CameHome` |
| `encounter.scn` | R-030・R-031 | 出会うまで歩き、戦って勝つ(全体の台本)。森で薬・薬切れ | `Encountered`・`Battle(..)`・`BattleEnded(Won)`・`Ignored(NoPotion)` |
| `boss.scn` | R-031・R-010 | `#!from boss` からヌシを倒して村へ帰り、薬草を渡す | `clear` |
| `gameover.scn` | R-060 | 剣も薬もなしでヌシに挑む(`#!from forest`)。決着の後の操作 | `gameover`・`Ignored(Finished)` |
| `ignored.scn` | 4 章 | 全体の `Ignored` の理由(始める前・2回目・ここではできない・お金・満タン・壁) | — |
| `shop.scn` | 4 章 | `#!from boss` から村へ戻り、剣・薬が満ちているときの理由 | `HaveSword`・`BagFull` |
| `clear.scn` | 全体 | 遊び手の操作列を書き出したもの(`#!format brief`・`#!quiet`) | `clear` |
| `battle/basic.scn` | B-001〜B-020 | `battle` を単独で: 攻撃・防御・薬・逃げる | `won` / `fled` |
| `battle/ignored.scn` | 4.2 | 戦闘の `Ignored` の全理由 | — |
| `battle/boss.scn` | B-014〜B-016 | `battle` を単独で: ヌシの溜め(防御で受ける)・怒り | `Charged`・`Enraged`・`won` か `lost` |

開始局面(`Starts`): `forest` = `start 1`・`talk`・`go_out` の直後、`boss` = `start 2` から作り、剣と薬3つを持ち HP 満タンでヌシの1つ下のマス (4,3)(シード 2 は、遊び手と同じ戦い方で勝てる局面。シード 1 は負ける)。

## 13. 決めたこと

| # | 内容 | 決定 |
|---|---|---|
| U-01 | 敵・店の数値で、遊び手がクリアも失敗もするか | する。遊び手 100 シードで clear 30・gameover 70(ヌシ 28・オオカミ 31・スライム 11)。数値は変えない |
| U-02 | 親が子のコマンドを同じ名前で並べ直す手間 | 委譲の関数 3つ(各3行)と `potion` の局面による振り分け、委譲の本体は約20行。手で書く |
| U-03 | 戦闘の `Ignored` を親の `Ignored` に言い換えるか、包んだまま出すか | 包んだまま。ログは `[戦闘] (無視: 逃げられない)` と読める |
| U-04 | ヌシの溜め・怒りの数値で、剣と薬3つのとき勝ったり負けたりするか | する。戦闘だけで 100 シード。剣と薬3つで勝ち 58、薬2つで 26、剣なし・薬なしは 0 |
