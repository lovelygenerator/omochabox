# 第4回 森のおつかい(シーンのある RPG・行動駆動)

[目次](README.md) / [2. チュートリアル](02-tutorial.md) / 前: [第3回](02-3-auction.md) / 次: [第5回](02-5-paint.md)

村の長老に頼まれ、森の奥のヌシを倒して薬草を持ち帰る小さな RPG です。村・森・戦闘の3つのシーンがあります。完成品は `examples/tutorial/04-errand/`。

```sh
cargo run -p tutorial-errand -- errand examples/tutorial/04-errand/scenarios/clear.scn   # 全体
cargo run -p tutorial-errand -- errand examples/tutorial/04-errand/scenarios/boss.scn    # ヌシの手前から(#!from boss)
cargo run -p tutorial-errand -- battle examples/tutorial/04-errand/scenarios/battle/boss.scn   # 戦闘だけ
cargo run -p tutorial-errand-view                                                          # 画面で遊ぶ
cargo test -p tutorial-errand
```

この回で覚えること:

- **シーンをどこで分けるか**: 同じゲームの中で、3つのシーンを3通りの分け方で書いて比べる
- **似たシーンをまとめる**: 通常戦とヌシ戦を1つの戦闘にし、違いを値と1つの関数に閉じ込める
- 行動駆動(1コマンド = 1手)の時間の進め方
- 途中の局面から台本を始める(開始局面)

## 5つの問い

| 問い | 答え | これまでとの違い |
|---|---|---|
| 状態は何か | シーン(局面)・勇者(HP・お金・薬・剣)・頼まれ事・森の位置・歩数・乱数。戦闘中は戦闘の状態 | シーンごとに持つものが変わる |
| 誰がいつ操作するか | 1人が、いつでも1手 | シーンごとに使えるコマンドが違う |
| 時間はどう進むか | 行動駆動。ステップを使わない。戦闘は1コマンド = 1ターン | 時間は操作でしか進まない |
| 誰に何が見えないか | なし | — |
| どう終わるか | 薬草を渡したら `clear`、戦闘で倒れたら `gameover` | — |

## 行動駆動: ステップを使わない

このゲームでは、何もしなければ何も起きません。時間はコマンドでしか進まないので、`#[rule(on_step)]` を1つも書きません。

- `Fuzz` は `.no_steps()` で、毎手コマンドを選びます(遊び手が `None` を返したら終わり)
- 時計(`#[rule(clock)]`)を森を歩いた歩数にしているので、ログの見出しが歩数になります
- 決着まで、進行の状態はずっと入力待ちです

## シーンの3つの分け方

| シーン | 分け方 | どう書いたか |
|---|---|---|
| 村 | **局面の列挙** | 全体のルール集合の中で `Phase::Town` として書く |
| 森 | **関数に切り出す** | 地図と移動を `field.rs` の純粋関数にし、全体のルールから呼ぶ |
| 戦闘 | **ルール集合を入れ子にする** | `battle.rs` に別の `#[rules]` を置き、全体から委譲する |

局面は1つの列挙で持ちます。

```rust
pub enum Phase {
    Ready,
    Town,
    Field { at: Pos },
    Battle { at: Pos, battle: Battle }, // 戦闘の状態を丸ごと持つ
    Finished(End),
}
```

### 村: 局面の列挙

村だけの状態はなく、コマンド(`talk` `buy` `rest` `go_out`)は全体の状態(お金・薬・頼まれ事)を直接変えます。別に分けると受け渡しだけが増えるので、全体のルールの中に書きました。各コマンドの頭で「村にいるか」を確かめます。

```rust
#[rule(command)]
pub fn go_out(mut state: Errand) -> Outcome {
    if let Err(r) = state.in_town() {
        return ignored(state, r);
    }
    state.phase = Phase::Field { at: field::ENTRY };
    Outcome::only_event(state, Event::WentOut)
}
```

### 森: 関数に切り出す

地図の読み方と移動の判定は、全体の状態によらない計算です。`field.rs` の関数にして、`walk` から呼びます。関数の単体テスト(`tests/field.rs`)が書けます。

```rust
#[rule(command)]
pub fn walk(mut state: Errand, dir: Dir) -> Outcome {
    let Some(at) = state.field_pos() else { /* 森にいない */ };
    let Some((to, tile)) = field::step(at, dir) else {
        return ignored(state, Ignore::Wall);
    };
    // tile が村の入口なら村へ、ヌシのマスならヌシ戦、草むらなら 1/8 で出会う
}
```

### 戦闘: ルール集合を入れ子にする

戦闘は、始まり・ターン・決着のある、閉じた小さなゲームです。`battle.rs` に別の `#[rules]` を置き、単独でも動くようにしました。CLI の `battle` で戦闘だけの台本(`scenarios/battle/`)を流せ、戦闘だけで `Fuzz` と計測ができます。

全体のルールは、戦闘中のコマンドを子へ委譲します。

```rust
fn delegate(self, command: battle::rules::Command) -> Outcome {
    let Errand { phase: Phase::Battle { at, battle }, .. } = &self else { /* 戦闘中でない */ };
    let at = *at;
    battle::rules::Rules::handle(battle.clone(), command)
        .map_events(Event::Battle)                                     // 子の出来事を包む
        .map_state(|battle| Errand { phase: Phase::Battle { at, battle }, ..self }) // 局面に戻す
        .then(Errand::settle_battle) // 戦闘が終わっていれば勇者と乱数を戻す
}

#[rule(command)]
pub fn attack(state: Errand) -> Outcome {
    state.delegate(battle::rules::Command::Attack)
}
```

子の結果(`battle::Outcome`)を全体の結果にするのは、`Outcome` の3つの補助です。`map_events` で出来事を全体のイベントの型に包み、`map_state` で子の状態を全体の状態に戻し(持ち上げ)、`then` で続けて全体のルール(決着の確認)を適用します。出来事は起きた順につながります。

`potion` は森と戦闘で意味が違うので、局面で振り分けています。

### 比べると

| | 村(局面の列挙) | 森(関数に切り出す) | 戦闘(入れ子) |
|---|---|---|---|
| 共有する状態 | すべて | 位置だけ全体に置き、地図は定数 | 勇者の写しと乱数を出入りのたびに受け渡す |
| 単独のテスト | できない(全体の台本で) | 関数の単体テスト | 台本・`Fuzz`・計測が全部できる |
| 余分に書いたもの | 各コマンドの「村か」の確かめ | なし | 委譲の関数・受け渡し・イベントの包み |

入れ子の利点がいちばん出たのは計測です。ヌシ戦の数値を確かめるのに、村と森を通らずに済みました。

```rust
// 戦闘のルール集合だけで、ヌシ戦を 100 回
let runs = Fuzz::<battle::rules::Rules>::from_start(|rng| {
    battle::Battle::new(hero, Foe::Boss, omochabox::Rng::new(rng.next_u64()))
})
.seeds(0..100)
.no_steps()
.stop_on_finished()
.policy(fighter)
.run();
```

剣あり・薬3つで勝ち 58、薬なしで 0 でした。全体で測ると、ヌシに着く前の死亡と混ざって分かりません。

費用は、子のコマンドを親に並べ直すこと(子にコマンドを足すたびに親にも足す)と、勇者の HP・薬・乱数の受け渡しです。乱数は戦闘中は子が持つので、親の状態では `Option` にし、「戦闘中は親が乱数を持たない」を不変条件で確かめています。

**どう選ぶか**: シーンの間で共有する状態が多いほど分けると受け渡しが増えます。単独で台本とテストを回したいなら入れ子にします。コマンドが少なく計算だけなら関数で足ります。

## 似たシーンをまとめる: 通常戦とヌシ戦

通常戦とヌシ戦は、ターンの流れ(勇者の行動 → 決着の確認 → 敵の行動 → 決着の確認)が同じで、敵の振る舞いと少しの値だけが違います。別のルール集合に写すと、ターンの流れを2か所で直すことになり、テスト・台本も2組になります。そこで1つの戦闘にまとめ、違いを2か所に閉じ込めました。

| 違い | 置き場 |
|---|---|
| 値で書ける違い(強さ・お金・逃げられるか・倒すと薬草か) | 敵の定義の表 `FoeDef` |
| 振る舞いの違い(ヌシは3ターンごとに力をため、次のターンに2倍で攻撃する。HP が半分を切ると怒る) | 敵の行動を決める関数 `foe_action` と、怒りの判定 |

```rust
Foe::Boss => FoeDef {
    hp: 40, atk: 9, def: 3, gold: 0,
    can_run: false,
    charges: true,
    enrages: true,
    herb: true,
},

pub fn foe_action(b: &Battle) -> FoeAction {
    if b.charged {
        FoeAction::Smash
    } else if b.def().charges && b.turn % CHARGE_EVERY == CHARGE_EVERY - 1 {
        FoeAction::Charge
    } else {
        FoeAction::Attack
    }
}
```

ルールの中に `if foe == Boss` は1つもありません。ターンの流れは `Battle::turn` の1か所で、4つのコマンドが共有します。画面も敵の定義と溜め・怒りの状態から描くので、ヌシ専用の描き分けがありません。

## 途中の局面から始める

ヌシ戦を確かめる台本のたびに、村で買い物をして森を歩くのは手間です。表示の型に `Starts` を実装して、名前つきの開始局面を登録します。

```rust
impl Starts for ErrandText {
    const STARTS: &'static [&'static str] = &["forest", "boss"];

    fn start(name: &str) -> Option<Errand> {
        match name {
            "forest" => Some(errand::at_forest(1)),
            "boss" => Some(errand::before_boss(2)),
            _ => None,
        }
    }
}
```

台本の先頭に `#!from boss` と書けば(CLI なら `--from boss`)、その局面から始まります。局面はゲーム側の関数で作るので、状態を保存したファイルは要りません。同じ名前からは毎回同じ局面になります。

```
#!from boss
# ヌシ戦: 剣と薬3つ・HP 満タンでヌシの1つ下から
show
walk up
attack
…
```

戦闘のルール集合では、局面づくりに仕込みのコマンド `begin`(`#[rule(command, staging)]`)を使います。仕込みは台本・テストのためだけのコマンドで、網羅の検査から外れ、ほかの役割のログには出ません。

## 1つのクレートに2つのルール集合

`ENTRIES` に2つ登録すると、CLI の名前で選べます。

```rust
pub const ENTRIES: &[Entry] = &[
    Entry::new::<ErrandText>("errand").starts::<ErrandText>(),
    Entry::new::<BattleText>("battle"),
];
```

台本のディレクトリも分け(`scenarios/` と `scenarios/battle/`)、スナップショットのテストを2本にしています。

## 画面

`tutorial-errand-view` は、局面ごとに描き方を切り替えます(村・森の地図・戦闘)。行動駆動なので時間は進めず、台本は一定の間隔で1手ずつ当てます。

## まとめ

- シーンの分け方は3つ: 局面の列挙・関数に切り出す・ルール集合の入れ子
- 選ぶ基準は、共有する状態の多さ・単独で台本とテストをしたいか・コマンドの数
- 似たシーンは分けない。値の違いは定義の表、振る舞いの違いは1つの関数に置く
- 途中の局面は `Starts` と `#!from` で、ゲーム側の関数から作る

## 次へ

[第5回](02-5-paint.md)では、2人が同時にリアルタイムで遊び、通信で状態を揃えるゲームを作ります。
