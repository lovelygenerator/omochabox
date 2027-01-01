//! 役割ごとの見え方([`Visibility`]・[`Scope`]・[`Seen`])。

use std::fmt;
use std::str::FromStr;

use super::RuleSet;

/// 誰に何が見えるか(役割)を外周に教える、任意のトレイト。ルール集合の型 `Rules` に実装する。
///
/// 隠れ情報(手札・盗んだ札・伏せたシード)は**ゲームのルール**なので、表示の側ではなくルールの側に置く。
/// 外周(台本のログ・CLI の `--as`)は、役割ごとにイベントとコマンドを [`Scope`] に従って伏せる。
/// 審判(役割を指定しない見る人)は常に全部を見る。
///
/// - 役割は名前で読み書きする(`Display` / `FromStr`。台本・CLI の `--as p3`・`Status::awaiting_from` と同じ表記)
/// - コマンドの見え方は、既定で「仕込みのコマンドは審判だけ、ほかは全員」
/// - 隠れ情報を伏せるのはログと表示まで。ロックステップの通信(`net::Lockstep`)は全員が状態全体を持つので、
///   相手のプログラムからは隠せない。本当に隠すには [`Observe`] を実装し、正本を持つ側(`net::Host`)が
///   役割ごとの見え方だけを送る
///
/// ```ignore
/// impl omochabox::Visibility for rules::Rules {
///     type Role = Role;   // spectator / p1 / p2 …
///     fn roles(state: &Game) -> Vec<Role> { ... }
///     fn event_scope(event: &Event) -> Scope<Role, Event> {
///         match event {
///             Event::Stole { thief, victim, card } => Scope::Redacted {
///                 full: vec![Role::Seat(*thief), Role::Seat(*victim)],
///                 others: Event::Stole { thief: *thief, victim: *victim, card: None },
///             },
///             Event::Ignored { seat, .. } => Scope::Only(vec![Role::Seat(*seat)]),
///             _ => Scope::All,
///         }
///     }
/// }
/// ```
pub trait Visibility: RuleSet {
    /// 見る人の役割(審判を除く。観戦者・各席など)
    type Role: Clone + PartialEq + fmt::Display + FromStr + 'static;

    /// その状態でありうる役割の一覧(観戦者を含む)。テストで全部の役割の見え方を確かめるときなどに使う。
    fn roles(state: &Self::State) -> Vec<Self::Role>;

    /// イベントの見え方。
    fn event_scope(event: &Self::Event) -> Scope<Self::Role, Self::Event>;

    /// コマンド(台本・ログに出る操作の行)の見え方。既定は「仕込みのコマンド(`staging`)は審判だけ、ほかは全員」。
    fn command_scope(command: &Self::Command) -> Scope<Self::Role, Self::Command> {
        if Self::is_staging(command) {
            Scope::Only(Vec::new())
        } else {
            Scope::All
        }
    }

    /// 役割 `role`(`None` は審判)から見たイベント。見えなければ `None`、伏せた値が見えるならその値。
    fn event_as(event: &Self::Event, role: Option<&Self::Role>) -> Option<Self::Event>
    where
        Self::Event: Clone,
    {
        match Self::event_scope(event).seen_by(role) {
            Seen::Hidden => None,
            Seen::Same => Some(event.clone()),
            Seen::Other(other) => Some(other),
        }
    }
}

/// 役割から見た状態(観測)を外周に教える、任意のトレイト。[`Visibility`] に加えて、ルール集合の型に実装する。
///
/// 遊び手(`testing::RolePolicy`)と通信(`net::Host` / `net::Client`)は、役割ごとに
/// [`view`](Self::view) の値と、その役割に見えるイベント([`Visibility::event_as`])だけを受け取る。
/// 状態全体を渡さないので、人には見えない手札・山の順・乱数の未来を使ってしまうことがない。
///
/// ```ignore
/// impl omochabox::Observe for rules::Rules {
///     type View = View;                       // ゲーム側の「ある役割から見た状態」の型
///     fn view(state: &Game, role: Option<&Role>) -> View {
///         view::view(state, role.copied())    // 見本の規約の関数 view(state, Option<Role>) をそのまま使う
///     }
///     fn may_issue(command: &Command, role: &Role) -> bool {
///         command.seat().map_or(false, |seat| *role == Role::Seat(seat)) // 自分の席のコマンドだけ
///     }
/// }
/// ```
pub trait Observe: Visibility {
    /// ある役割から見た状態。`Debug` は表示とテストの失敗のメッセージに使う
    type View: Clone + PartialEq + fmt::Debug + 'static;

    /// 役割 `role`(`None` は審判)から見た状態。審判の見え方は全部を含めてよい。
    fn view(state: &Self::State, role: Option<&Self::Role>) -> Self::View;

    /// 役割 `role` がこのコマンドを出してよいか。正本を持つ側(`net::Host`)が、届いたコマンドを
    /// 当てる前に確かめる(ほかの席のコマンドを出させない)。既定は「仕込みのコマンドは誰も出せない、ほかは全部よい」。
    fn may_issue(command: &Self::Command, role: &Self::Role) -> bool {
        let _ = role;
        !Self::is_staging(command)
    }
}

/// イベント・コマンドの見え方([`Visibility`])。審判は常に元の値を見る。
#[derive(Clone, PartialEq, Debug)]
pub enum Scope<R, T> {
    /// 全員に元の値
    All,
    /// 並べた役割(と審判)にだけ元の値。ほかの役割には何も見えない
    Only(Vec<R>),
    /// `full` の役割(と審判)には元の値、ほかの役割には伏せた値 `others`
    /// (盗んだ札を伏せた「1 枚盗んだ」など)。伏せた値は、その役割が観測したものそのもの
    Redacted {
        /// 元の値を見る役割
        full: Vec<R>,
        /// ほかの役割に見せる値
        others: T,
    },
}

/// ある役割から見た値([`Scope::seen_by`] の結果)。
#[derive(Clone, PartialEq, Debug)]
pub enum Seen<T> {
    /// 見えない
    Hidden,
    /// 元の値が見える
    Same,
    /// 伏せた値が見える
    Other(T),
}

impl<R: PartialEq, T> Scope<R, T> {
    /// 役割 `role`(`None` は審判)から見た値。
    pub fn seen_by(self, role: Option<&R>) -> Seen<T> {
        let Some(role) = role else {
            return Seen::Same;
        };
        match self {
            Scope::All => Seen::Same,
            Scope::Only(roles) => {
                if roles.contains(role) {
                    Seen::Same
                } else {
                    Seen::Hidden
                }
            }
            Scope::Redacted { full, others } => {
                if full.contains(role) {
                    Seen::Same
                } else {
                    Seen::Other(others)
                }
            }
        }
    }
}
