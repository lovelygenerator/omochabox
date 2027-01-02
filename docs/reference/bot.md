# 対戦相手(`omochabox-bot`)

[リファレンスの目次](README.md)

コンピュータの対戦相手を作るクレートである。考え方は共通の部品で、強さと性格はデータである。依存はコア(`omochabox`)だけである。

```toml
[dependencies]
omochabox-bot = "0.1"
```

このクレートはルールの一部ではない。対戦相手は、ほかの遊び手と同じようにコマンドを出すだけである。

## 対戦相手の形 `Bot<R>`

| 項目 | 約束 |
|---|---|
| `choose(rng, sight)` | 次のコマンドを返す。出す手がなければ `None` |
| `reset()` | 新しいゲームの前に呼ばれる。覚えたことを忘れる。既定では何もしない |
| `Sight` | 役割(`role`)・役割から見た状態(`view`)・前に選んでから見えたイベント(`seen`) |
| `ask(bot, rng, state, role)` | 状態から見え方を作って、1手を聞く。`seen` は空である |

- ルール集合に `omochabox::Observe` を実装する。隠れた情報のないゲームでは、`view` が状態の写しを返す。
- 対戦相手が受け取るのは見え方だけである。状態全体は渡らない。
- 乱数は、渡された `omochabox::Rng` だけから引く。考える量は手の数で決め、時間では決めない。同じ乱数と同じ見え方からは、同じ手が返る。

呼ぶ側は2つある。

| 場所 | 呼び方 |
|---|---|
| 画面 | `ask::<Rules>(&mut npc, &mut rng, state, &role)` |
| テスト・計測 | `Seats::new().bot(役割, npc)`([testing.md](testing.md)) |

## 強さ `Skill` と対戦相手 `Npc<S>`

| 指定 | 意味 |
|---|---|
| `Skill::new(depth)` | 両者の手を合わせて `depth` 手先まで読む。自分の手を1と数える。0 は 1 とみなす |
| `.slip(percent)` | `percent`% の手番で、考えずに合法手のどれかを指す |
| `.margin(n)` | 最善から `n` 点以内の手のどれかを指す。単位はゲームの点数である |

- `slip` と `margin` を付けなければ、最も点数の高い手だけから選ぶ。同点の手は乱数で選ぶ。
- `Npc::new(名前, Skill, 性格)` が対戦相手の1人である。性格の型 `S` はゲームが決める。ふつうは局面の点数の重みである。
- `Bot` は `Npc<S>` に1回だけ実装する。相手を増やすときは、一覧に1行足す。

```rust
pub const ROSTER: &[Npc<Style>] = &[
    Npc::new("novice", Skill::new(1).slip(50).margin(20), BALANCED),
    Npc::new("expert", Skill::new(3), BALANCED),
    Npc::new("greedy", Skill::new(3), GREEDY),
];

impl Bot<Rules> for Npc<Style> {
    fn choose(&mut self, rng: &mut Rng, sight: &Sight<'_, Rules>) -> Option<Command> {
        let node = Node::new(sight.view(), &self.style)?;
        let at = self.skill.choose(rng, &node)??;
        Some(Command::Place { at })
    }
}
```

性格を変えると強さも変わる。相手を足したら、総当たり表(`testing::Matchup`)で測る。

## 先読み `search`

2人が交互に指し、隠れた情報も乱数もないゲームに使う。アルファ・ベータ法で、総当たりで読んだときと同じ手を返す。

ゲームは、先読み用の局面に `Position` を実装する。状態そのものより、盤と手番だけを持つ軽い値がよい。

| 項目 | 約束 |
|---|---|
| `type Move` | 手 |
| `moves()` | 合法手。よさそうな手を先に並べると速い |
| `play(mv)` | 手を当てた局面。手番は相手に移る |
| `score()` | **手番の側から見た**点数。大きいほどよい |
| `look(depth, ply)` | この局面をどう見るか。既定は、合法手がないか `depth` が 0 なら `score`、そうでなければ合法手 |
| `noisy()` | `Look::Stand` の先で読む手(駒を取る手など)。既定は空 |

`look` の返す値:

| 値 | 意味 | 使う所 |
|---|---|---|
| `Score(点)` | 読むのをやめ、この点とする | 終局・深さの終わり |
| `Moves(手)` | 手を1つずつ読む。深さを1使う | ふつうの局面 |
| `Forced(手)` | 深さを使わずに読む | パス・受けが1つしかない局面 |
| `Stand(点)` | この点で止めるか、`noisy` の手を読み進めるかの、よいほう | 駒の取り合いの途中 |

- 合法手が多すぎるゲームでは、`Moves` に見込みのある手だけを渡してよい。`slip` の手は `moves` の全部から選ぶ。
- `depth` は残りの深さ、`ply` は今の局面からの手数である。
- 勝ちの点は `search::WIN` を使う。`ply - WIN` を負けの点にすると、早い勝ちと遅い負けを選ぶ。
- `Forced` と `Stand` の先も、`search::MAX_PLY` 手で止まる。
- `search::best(局面, 深さ, 幅)` は、最善から幅以内の手を点数つきで返す。

見本: `boardgame/reversi`(パス)・`boardgame/chess`(駒の取り合い・詰みの早さ)の `src/bot.rs`。
