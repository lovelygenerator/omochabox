//! The catalog table: for each mechanic, its rules in words and the terms they use.
//!
//! The aim is for people, generative AI and code to talk about the rules of a game in the same words (the ubiquitous
//! language of the game). A term has a name, aliases, an identifier in code and a meaning, and [`crate::Glossary`] uses
//! it to link the words of a document to their descriptions. The contents of the catalog are in Japanese.

use crate::lang::pick;

/// The kind of an entry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A scaffold: generated with state and command names that fit your game (`pattern apply`; see [`Mechanic::params`])
    Pattern,
    /// A part: use the functions and value types of `omochabox-kit` as they are
    Part,
    /// A feature: how to use a feature of the framework, and the idea behind it
    Feature,
}

impl Kind {
    /// The name of the kind (`pattern` / `part` / `feature`)
    pub fn name(self) -> &'static str {
        match self {
            Kind::Pattern => "pattern",
            Kind::Part => "part",
            Kind::Feature => "feature",
        }
    }

    /// The name shown in text output
    pub fn label(self) -> &'static str {
        match self {
            Kind::Pattern => pick!("scaffold", "足場"),
            Kind::Part => pick!("part", "部品"),
            Kind::Feature => pick!("feature", "機能"),
        }
    }
}

/// A term: a word used to talk about the rules, and the identifier it has in code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Term {
    /// The name (the word to find in documents)
    pub name: &'static str,
    /// Aliases (words with the same meaning, found in documents in the same way)
    pub aliases: &'static [&'static str],
    /// The identifier in code (a name the scaffold generates, or a type or function to use)
    pub ident: &'static str,
    /// The meaning, in one or two sentences
    pub meaning: &'static str,
}

/// A parameter of a scaffold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Param {
    /// The name (`--param name=value`)
    pub name: &'static str,
    /// What it means and how to write it
    pub meaning: &'static str,
    /// The default value
    pub default: &'static str,
}

/// One entry of the catalog (a mechanic).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mechanic {
    /// The identifier (`pattern show <id>`)
    pub id: &'static str,
    /// The name
    pub name: &'static str,
    /// Aliases (used for searching)
    pub aliases: &'static [&'static str],
    /// The kind
    pub kind: Kind,
    /// A one-line description
    pub summary: &'static str,
    /// The rules in words, as a list, written so that they can go into a specification as they are
    pub rules: &'static [&'static str],
    /// The terms this mechanic uses
    pub terms: &'static [Term],
    /// The features and parts of the framework it uses
    pub uses: &'static [&'static str],
    /// Tags for the purpose (used for searching)
    pub tags: &'static [&'static str],
    /// Where the samples are (paths in the repository)
    pub see: &'static [&'static str],
    /// The parameters of the scaffold (only for scaffolds)
    pub params: &'static [Param],
}

impl Mechanic {
    /// Whether a scaffold can be generated
    pub fn has_template(&self) -> bool {
        self.kind == Kind::Pattern
    }
}

/// The catalog, in display order. Its contents are in Japanese.
pub const CATALOG: &[Mechanic] = &[
    Mechanic {
        id: "state-machine",
        name: "状態機械",
        aliases: &["局面", "フェーズ", "ステートマシン"],
        kind: Kind::Pattern,
        summary: "決まった状態のどれか1つにあり、コマンドで決まった遷移だけをする",
        rules: &[
            "状態はいつも宣言したもののどれか1つで、始めは最初に並べた状態にある",
            "コマンドごとに「どの状態からどの状態へ」を表で決め、表にない組み合わせは状態を変えずに無効操作として記録する",
            "遷移したときは、どこからどこへ移ったかを出来事として残す",
        ],
        terms: &[
            Term {
                name: "状態",
                aliases: &["局面"],
                ident: "State",
                meaning: "今どの段階にあるか。宣言した値のどれか1つ",
            },
            Term {
                name: "遷移",
                aliases: &[],
                ident: "Event::Moved",
                meaning: "コマンドで状態が別の状態へ移ること。移った前後を出来事に残す",
            },
        ],
        uses: &["#[rules]", "Outcome", "testing::Fuzz", "testing::Driver::script"],
        tags: &["局面", "扉", "手順", "モード", "遷移表"],
        see: &["examples/tips/ignored-events", "examples/tips/diagram"],
        params: &[
            Param {
                name: "states",
                meaning: "状態の名前をカンマで区切る(snake_case)。最初が始めの状態",
                default: "closed,open,locked",
            },
            Param {
                name: "transitions",
                meaning: "コマンド:前>後 をカンマで区切る。同じコマンドを何度書いてもよい",
                default: "open:closed>open,close:open>closed,lock:closed>locked,unlock:locked>closed",
            },
        ],
    },
    Mechanic {
        id: "cooldown",
        name: "待ち時間",
        aliases: &["クールダウン", "タイマー", "リキャスト"],
        kind: Kind::Pattern,
        summary: "使うと決まったステップ数だけ使えなくなり、ステップごとに減って 0 で再び使える",
        rules: &[
            "待ち時間が 0 のときだけ使える。使うと待ち時間は決めた長さになる",
            "待ち時間が残っているときに使おうとしても状態は変わらず、残りを添えて無効操作として記録する",
            "ステップごとに待ち時間は 1 減り、0 になったときに使えるようになったことを出来事として残す",
        ],
        terms: &[
            Term {
                name: "待ち時間",
                aliases: &["クールダウン"],
                ident: "State::cooldown",
                meaning: "次に使えるまでの残りのステップ数。0 なら使える",
            },
            Term {
                name: "ステップ",
                aliases: &["ティック"],
                ident: "RuleSet::step",
                meaning: "時間の1単位。ターン制なら1ターン、リアルタイムなら1ティック。毎ステップのルールが順に動く",
            },
        ],
        uses: &["#[rule(on_step)]", "Outcome", "testing::Fuzz"],
        tags: &["時間", "技", "射撃", "生産", "ティック"],
        see: &["examples/tips/turn-vs-tick", "examples/game/rts/skirmish"],
        params: &[Param {
            name: "cooldown",
            meaning: "使った後に使えないステップ数(1 以上の整数)",
            default: "3",
        }],
    },
    Mechanic {
        id: "resource",
        name: "資源",
        aliases: &["在庫", "所持金", "コスト", "マナ"],
        kind: Kind::Pattern,
        summary: "上限のある量を増やし、足りるときだけ払う",
        rules: &[
            "量は 0 以上、上限以下にとどまる",
            "増やすとき上限を超えた分は捨て、捨てた量を出来事に残す",
            "払うのは足りるときだけ。足りなければ状態を変えず、要る量と持っている量を添えて無効操作として記録する",
        ],
        terms: &[
            Term {
                name: "資源",
                aliases: &["在庫"],
                ident: "State::amount",
                meaning: "持っている量。0 以上、上限以下",
            },
            Term {
                name: "上限",
                aliases: &[],
                ident: "MAX",
                meaning: "持てる量の最大。超えた分は捨てる",
            },
        ],
        uses: &["#[rules]", "Outcome", "testing::Fuzz"],
        tags: &["経済", "買う", "払う", "お金", "建てる"],
        see: &["examples/tips/fuzz", "examples/game/boardgame/frontier"],
        params: &[
            Param {
                name: "max",
                meaning: "上限(整数)",
                default: "10",
            },
            Param {
                name: "start",
                meaning: "始めの量(上限以下の整数)",
                default: "0",
            },
        ],
    },
    Mechanic {
        id: "ignored",
        name: "無効操作",
        aliases: &["効かなかった操作", "Ignored"],
        kind: Kind::Feature,
        summary: "局面に合わない操作は、黙って無視せず理由つきの出来事で返す",
        rules: &[
            "効かなかった操作は状態を変えない",
            "効かなかったことは理由を添えた出来事として残し、ログと計測で数えられるようにする",
        ],
        terms: &[Term {
            name: "無効操作",
            aliases: &[],
            ident: "Event::Ignored",
            meaning: "状態を変えなかった操作。理由を添えて出来事に残す",
        }],
        uses: &["Outcome::only_event", "Fuzz::ignored", "Coverage::assert_labels"],
        tags: &["入力", "検査", "ログ"],
        see: &["examples/tips/ignored-events", "examples/tips/coverage"],
        params: &[],
    },
    Mechanic {
        id: "turn",
        name: "手番と入力待ち",
        aliases: &["ターン", "順番", "決着"],
        kind: Kind::Feature,
        summary: "誰の入力を待っているか、決着したかをルールが外周に教える",
        rules: &[
            "入力を待つ間は、待っている役割の名前を外周に知らせる",
            "決着したら結果の種類と、得点などの属性・順位を知らせる",
        ],
        terms: &[
            Term {
                name: "手番",
                aliases: &[],
                ident: "Status::AwaitingInput",
                meaning: "入力を待っている役割。待っている間はステップを進めても何も起きない",
            },
            Term {
                name: "決着",
                aliases: &[],
                ident: "Status::Finished",
                meaning: "ゲームが終わったこと。結果の種類(短い識別子)・属性・順位を持つ",
            },
        ],
        uses: &["#[rule(status)]", "Status", "advance"],
        tags: &["ターン制", "勝ち負け", "順位"],
        see: &["examples/tips/status"],
        params: &[],
    },
    Mechanic {
        id: "hidden-info",
        name: "隠れ情報",
        aliases: &["見え方", "手札", "霧"],
        kind: Kind::Feature,
        summary: "誰に何が見えるかをルールで決め、ログ・遊び手・通信がそれに従う",
        rules: &[
            "役割(観戦者・各席)ごとに、出来事が見えるか・伏せた値が見えるかを決める",
            "役割から見た状態を1つの関数で決め、画面・遊び手・通信はそれだけを読む",
            "審判は役割に含めず、いつも全部を見る",
        ],
        terms: &[
            Term {
                name: "役割",
                aliases: &[],
                ident: "Visibility::Role",
                meaning: "見る人の立場(観戦者・各席)。審判は含めない",
            },
            Term {
                name: "見え方",
                aliases: &["観測"],
                ident: "Observe::view",
                meaning: "ある役割から見た状態。伏せた値を含まない",
            },
            Term {
                name: "審判",
                aliases: &[],
                ident: "None",
                meaning: "役割を指定しない見る人。全部が見える",
            },
        ],
        uses: &["Visibility", "Scope", "Observe", "testing::Seats", "net::Host"],
        tags: &["カード", "伏せる", "霧", "通信"],
        see: &["examples/tips/roles", "examples/tutorial/02-duel"],
        params: &[],
    },
    Mechanic {
        id: "seeded-random",
        name: "シード付きの乱数",
        aliases: &["乱数", "運", "シャッフル"],
        kind: Kind::Feature,
        summary: "乱数は状態に持ち、同じシードからは必ず同じ結果になる",
        rules: &[
            "乱数は状態の中に持ち、ルールの外から取らない",
            "同じ状態と同じコマンドの列からは、いつも同じ結果になる",
        ],
        terms: &[Term {
            name: "シード",
            aliases: &[],
            ident: "omochabox::Rng",
            meaning: "乱数の列を決める数。同じシードからは同じ列になる",
        }],
        uses: &["omochabox::Rng", "Reseed", "Lookahead::reseeded"],
        tags: &["運", "山札", "ドロップ", "再現"],
        see: &["examples/tips/seeded-random", "examples/tips/lookahead"],
        params: &[],
    },
    Mechanic {
        id: "random-streams",
        name: "用途ごとの乱数の流れ",
        aliases: &["乱数の流れ"],
        kind: Kind::Part,
        summary: "用途ごとに重ならない乱数の列を分け、一方を引いても他方の結果が変わらないようにする",
        rules: &["用途(地形・敵・落とし物など)ごとに別の乱数の列を使い、ある用途で引く回数が変わってもほかの用途の結果は変わらない"],
        terms: &[Term {
            name: "乱数の流れ",
            aliases: &[],
            ident: "omochabox_kit::streams::split",
            meaning: "1つのシードから作る、重ならない乱数の列の組",
        }],
        uses: &["omochabox_kit::streams::split", "omochabox::Rng::jump"],
        tags: &["乱数", "生成", "再現"],
        see: &[],
        params: &[],
    },
    Mechanic {
        id: "grid",
        name: "格子",
        aliases: &["盤", "マス", "タイル"],
        kind: Kind::Part,
        summary: "升目の盤。升ごとの値と、隣の升(4方向・8方向)を引く",
        rules: &["盤は決まった大きさの升目で、升はゲームの座標の型で指す", "隣の升は4方向か8方向のどちらかで決め、盤の外は含めない"],
        terms: &[
            Term {
                name: "升",
                aliases: &["マス"],
                ident: "omochabox_kit::Coord",
                meaning: "格子の1つの位置。ゲームの座標の型で表す",
            },
            Term {
                name: "隣",
                aliases: &["近傍"],
                ident: "omochabox_kit::Neighborhood",
                meaning: "ある升に接する升。4方向(Four)か8方向(Eight)",
            },
        ],
        uses: &["omochabox_kit::Grid", "omochabox_kit::DynGrid"],
        tags: &["盤", "地図", "パズル", "経路"],
        see: &["examples/game/roguelike/delve", "examples/game/rts/skirmish"],
        params: &[],
    },
    Mechanic {
        id: "agenda",
        name: "予定表",
        aliases: &["予約", "時限", "イベント表"],
        kind: Kind::Part,
        summary: "何手目に何が起きるかを並べ、期日の来たものを取り出す",
        rules: &["予定は期日と種類で並び、同じ期日なら種類の順に起きる", "取り消した予定は起きない"],
        terms: &[Term {
            name: "予定",
            aliases: &[],
            ident: "omochabox_kit::Agenda",
            meaning: "期日(何手目か)と種類の組。期日が来たら取り出して処理する",
        }],
        uses: &["omochabox_kit::Agenda"],
        tags: &["時間", "時限", "毒", "燃料"],
        see: &[],
        params: &[],
    },
    Mechanic {
        id: "simultaneous",
        name: "同時解決",
        aliases: &["同時", "一斉"],
        kind: Kind::Feature,
        summary: "ステップの始まりの状態で全員の判断を決めてから、まとめて当てる",
        rules: &["同じステップの全員の判断は、そのステップの始まりの状態だけから決める", "判断を決め終えてから、まとめて状態に当てる(先に動いた者が得をしない)"],
        terms: &[Term {
            name: "同時解決",
            aliases: &[],
            ident: "#[rule(on_step)]",
            meaning: "全員の判断をステップの始まりの状態で決め、まとめて当てること",
        }],
        uses: &["#[rule(on_step)]", "sync::CommandQueue"],
        tags: &["リアルタイム", "対戦", "RTS"],
        see: &["examples/tips/aggregate", "examples/tutorial/05-paint"],
        params: &[],
    },
    Mechanic {
        id: "rollback",
        name: "巻き戻し",
        aliases: &["ロールバック"],
        kind: Kind::Feature,
        summary: "遅れて届いた入力を、そのティックの写しからやり直して取り込む",
        rules: &["届くまでの入力は「なかった」ものとして進める", "遅れた入力が届いたら、そのティックの写しからやり直し、最初から正しい入力で進めた結果と同じにする"],
        terms: &[Term {
            name: "写し",
            aliases: &["スナップショット"],
            ident: "sync::Snapshot",
            meaning: "ある時点のティックと状態の組。巻き戻し・途中参加に使う",
        }],
        uses: &["sync::Rollback", "sync::Snapshot"],
        tags: &["通信", "対戦", "格闘"],
        see: &["examples/tips/replay-snapshot"],
        params: &[],
    },
];

/// Looks up an entry by its identifier.
pub fn find(id: &str) -> Option<&'static Mechanic> {
    CATALOG.iter().find(|m| m.id == id)
}
