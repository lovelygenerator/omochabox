//! ランダムな操作列での検査([`fuzz`])。

use std::ops::RangeInclusive;

use omochabox::RuleSet;
use omochabox_runtime::testing::{Fuzz, Policy, Rng};

use super::game::Kind;
use super::rules::{say, show, Command, Event, RuleFile, Rules, State};

/// 宣言されたコマンドから、どれかを同じ確率で選ぶ遊び手。コマンドを足しても書き足さなくてよい。
///
/// 引数は、整数なら与えた範囲から、bool と列挙は全部の値から、文字列は決まった候補(空・1語・空白を含む)から選ぶ。
#[derive(Clone, Debug)]
pub struct AnyCommand {
    ints: RangeInclusive<i64>,
}

impl AnyCommand {
    /// 整数の引数を `ints` から選ぶ。受け付けない値(負の数など)も少し入る範囲にすると、断るルールも確かめられる。
    pub fn new(ints: RangeInclusive<i64>) -> Self {
        AnyCommand { ints }
    }

    fn word(&self, kind: &Kind, rng: &mut Rng) -> String {
        match kind {
            Kind::Int => rng.range(*self.ints.start(), *self.ints.end()).to_string(),
            Kind::Str => rng.pick(&["", "a", "b c"]).to_string(),
            Kind::Bool | Kind::Enum(..) => rng.pick(&kind.options()).to_string(),
        }
    }
}

impl<G: RuleFile> Policy<Rules<G>> for AnyCommand {
    /// コマンドが1つもなければ `None`(ステップを進める)。
    fn choose(&mut self, rng: &mut Rng, _: &State<G>) -> Option<Command> {
        let (name, words) = G::with(|game| {
            if game.commands.is_empty() {
                return None;
            }
            let declared = &game.commands[rng.index(game.commands.len())];
            let words = declared.params.iter().map(|p| self.word(&p.kind, rng));
            Some((declared.name, words.collect::<Vec<_>>()))
        })?;
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        Some(Rules::<G>::parse_command(name, &words).expect("a declared command can be read"))
    }
}

/// 操作の後、ルールが止まっていないか、出来事の文言と状態の表示が実行時エラーにならないかを確かめる。
///
/// [`fuzz`] は自動で確かめる。`Fuzz` を自分で組むときに `check` の中で呼ぶ。
///
/// # Errors
/// 止まった理由。
pub fn sound<G: RuleFile>(after: &State<G>, events: &[Event]) -> Result<(), String> {
    if let Some(reason) = after.stopped() {
        return Err(reason.to_string());
    }
    for event in events {
        say(event, after)?;
    }
    show(after).map(|_| ())
}

/// `G` のゲームを、宣言されたコマンドのランダムな操作列([`AnyCommand`])で確かめる `Fuzz` を作る。
///
/// 実行時エラー([`sound`])と決定論は、いつも確かめる。`check` は、そのゲームの不変条件(前の状態・後の状態・起きた
/// こと)。なければ `|_, _, _| Ok(())`。崩れると、最小にした再現手順(台本)つきで panic する。
///
/// 返した `Fuzz` に `check` を付け直すと、ここで付けた検査は外れる。操作列は `policy`・`command` で差し替えられる。
pub fn fuzz<'a, G: RuleFile>(
    ints: RangeInclusive<i64>,
    mut check: impl FnMut(&State<G>, &State<G>, &[Event]) -> Result<(), String> + 'a,
) -> Fuzz<'a, Rules<G>> {
    Fuzz::new()
        .policy(AnyCommand::new(ints))
        .command_chance(1, 2)
        .check(move |before, after, events| {
            sound(after, events)?;
            check(before, after, events)
        })
}
