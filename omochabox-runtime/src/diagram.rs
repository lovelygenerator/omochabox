//! 状態遷移図(Mermaid)の自動生成。
//!
//! ルールは純粋関数なので、初期状態から「与えうるコマンド」と「1ステップ」を総当たりで
//! 適用していけば、到達できる状態と遷移が機械的に求まる。それを Mermaid の
//! `stateDiagram-v2` として出す。ルールを書き換えれば図も変わるので、図が古くならない。
//!
//! ```ignore
//! use omochabox_runtime::diagram::Diagram;
//!
//! let text = Diagram::<Rules>::new()
//!     .start(Bomb::default())
//!     .commands([Command::Light { fuse: 1 }, Command::Light { fuse: 2 }])
//!     .label(|b| format!("fuse={:?} exploded={}", b.fuse, b.exploded))
//!     .mermaid();
//! ```
//!
//! - 状態の同一性は `label` が返す文字列で決める(同じ文字列 = 同じ状態)。
//!   状態の全情報が出る `Debug` 表記が既定。図に出したくない差(タイマーなど)を
//!   `label` で落とすと、状態数を抑えて見やすくできる
//! - 状態が変わらない操作(自己ループ)は、既定では描かない(`self_loops(true)` で描く)
//! - 「1ステップ」は `ON_STEP` を `order` 順に全部適用した結果を、ラベル `step` の遷移1本にする
//! - 状態が `max_states` 件を超えたら探索を打ち切り、図の末尾に注記を入れる
//! - 乱数・時刻に依存するルールでも、与えたコマンドと決定論のルールの範囲で求まる

use std::collections::HashMap;
use std::fmt::Debug;

use omochabox::RuleSet;

type LabelFn<'a, S> = Box<dyn Fn(&S) -> String + 'a>;

/// 状態遷移図の生成器。
pub struct Diagram<'a, R: RuleSet> {
    starts: Vec<R::State>,
    commands: Vec<R::Command>,
    label: LabelFn<'a, R::State>,
    max_states: usize,
    self_loops: bool,
    with_step: bool,
}

/// 探索の結果。
struct Graph<S> {
    labels: Vec<String>,
    /// 状態(`labels` と同じ順。同じ表記の状態は最初に見つけたもの)
    states: Vec<S>,
    starts: Vec<usize>,
    /// 表記から状態の番号を引く
    index: HashMap<String, usize>,
    /// 遷移の名前(コマンドの並びの順。最後は `step`)
    names: Vec<String>,
    /// (from, to, 遷移名の番号)。生成順。
    edges: Vec<(usize, usize, usize)>,
    truncated: bool,
}

impl<'a, R: RuleSet> Default for Diagram<'a, R>
where
    R::State: Debug,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, R: RuleSet> Diagram<'a, R>
where
    R::State: Debug,
{
    /// 状態の表記は `Debug`、上限は 200 状態、`step` の遷移あり、自己ループなし。
    pub fn new() -> Self {
        Self {
            starts: Vec::new(),
            commands: Vec::new(),
            label: Box::new(|s| format!("{s:?}")),
            max_states: 200,
            self_loops: false,
            with_step: true,
        }
    }
}

impl<'a, R: RuleSet> Diagram<'a, R>
where
    R::State: Clone,
    R::Command: Debug,
{
    /// 探索の出発点(初期状態)。複数回呼べる。
    pub fn start(mut self, state: R::State) -> Self {
        self.starts.push(state);
        self
    }

    /// 各状態で試すコマンド。引数のあるコマンドは、試したい値ごとに並べる。
    pub fn commands(mut self, commands: impl IntoIterator<Item = R::Command>) -> Self {
        self.commands.extend(commands);
        self
    }

    /// 状態の表記(= 同一性)。同じ文字列を返す状態は、図では1つにまとめる。
    pub fn label(mut self, label: impl Fn(&R::State) -> String + 'a) -> Self {
        self.label = Box::new(label);
        self
    }

    /// 探索する状態数の上限。
    pub fn max_states(mut self, max: usize) -> Self {
        self.max_states = max.max(1);
        self
    }

    /// 状態が変わらない操作も、自分自身への矢印として描く。
    pub fn self_loops(mut self, yes: bool) -> Self {
        self.self_loops = yes;
        self
    }

    /// 1ステップ(`ON_STEP` 全体)の遷移を描くか。
    pub fn steps(mut self, yes: bool) -> Self {
        self.with_step = yes;
        self
    }

    /// 到達できた状態の数(打ち切り前の確認用)。
    pub fn state_count(&self) -> usize {
        self.explore().labels.len()
    }

    /// 到達できる各状態から、`goal` を満たす状態へ(コマンドとステップを何回か当てて)届くかを調べる。
    ///
    /// 詰みの判定(どの操作をしても勝ちに届かない局面)を総当たりで確かめるときに使う。状態の同一性は `label`、
    /// 試す操作は `commands` と `steps` で、図と同じ探索をする。探索を打ち切ったとき(`max_states`)は、
    /// 打ち切った先へ届くかが分からないので [`Reaching::truncated`] が真になる。
    ///
    /// ```ignore
    /// let r = Diagram::<Rules>::new()
    ///     .start(endgame())
    ///     .commands(all_commands())
    ///     .label(|s| format!("{:?}", key(s)))   // 遊びに効かない差を落とす
    ///     .max_states(200_000)
    ///     .reaching(|s| s.won);
    /// assert!(!r.truncated);
    /// // ゲーム側の詰みの判定が健全か(詰みと言った局面からは本当に届かないか)
    /// for (_, state, reaches) in r.states() {
    ///     if doom(state).is_some() {
    ///         assert!(!reaches);
    ///     }
    /// }
    /// ```
    pub fn reaching(&self, goal: impl Fn(&R::State) -> bool) -> Reaching<R::State> {
        let graph = self.explore();
        let n = graph.labels.len();
        // 逆向きの辺をたどり、goal を満たす状態から逆に届く状態に印を付ける
        let mut back: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (from, to, _) in &graph.edges {
            back[*to].push(*from);
        }
        let mut reach = vec![false; n];
        let mut stack: Vec<usize> = (0..n).filter(|&i| goal(&graph.states[i])).collect();
        for &i in &stack {
            reach[i] = true;
        }
        while let Some(i) = stack.pop() {
            for &j in &back[i] {
                if !reach[j] {
                    reach[j] = true;
                    stack.push(j);
                }
            }
        }
        Reaching {
            labels: graph.labels,
            index: graph.index,
            states: graph.states,
            reach,
            edges: graph.edges.iter().map(|(f, t, _)| (*f, *t)).collect(),
            truncated: graph.truncated,
        }
    }

    /// Mermaid の `stateDiagram-v2` を返す。
    pub fn mermaid(&self) -> String {
        let graph = self.explore();
        let mut out = String::from("stateDiagram-v2\n");

        for (i, label) in graph.labels.iter().enumerate() {
            out.push_str(&format!("    state \"{}\" as s{i}\n", escape(label)));
        }
        for &s in &graph.starts {
            out.push_str(&format!("    [*] --> s{s}\n"));
        }

        // 同じ (from, to) の遷移は1本にまとめ、名前を「, 」でつなぐ。
        let mut merged: Vec<(usize, usize, Vec<&str>)> = Vec::new();
        let mut place: HashMap<(usize, usize), usize> = HashMap::new();
        let mut exits = vec![false; graph.labels.len()]; // ほかの状態へ進めるか
        for &(from, to, name) in &graph.edges {
            exits[from] |= from != to;
            let name = graph.names[name].as_str();
            let at = *place.entry((from, to)).or_insert_with(|| {
                merged.push((from, to, Vec::new()));
                merged.len() - 1
            });
            let names = &mut merged[at].2;
            if !names.contains(&name) {
                names.push(name);
            }
        }
        for (from, to, names) in &merged {
            out.push_str(&format!(
                "    s{from} --> s{to}: {}\n",
                escape_edge(&names.join(", "))
            ));
        }

        // どこにも進めない状態は終わりとして示す(自分自身への矢印だけの状態も含む)。
        for (i, _) in exits.iter().enumerate().filter(|(_, exits)| !**exits) {
            out.push_str(&format!("    s{i} --> [*]\n"));
        }
        if graph.truncated {
            out.push_str(&format!(
                "    %% 状態が {} 件に達したため探索を打ち切りました\n",
                self.max_states
            ));
        }
        out
    }

    /// 幅優先で、到達できる状態と遷移を集める。
    fn explore(&self) -> Graph<R::State> {
        let mut index: HashMap<String, usize> = HashMap::new();
        let mut labels: Vec<String> = Vec::new();
        let mut states: Vec<R::State> = Vec::new();
        let mut edges = Vec::new();
        let mut truncated = false;
        let mut starts = Vec::new();
        let mut names: Vec<String> = self.commands.iter().map(command_text).collect();
        names.push("step".to_string());

        for state in &self.starts {
            let label = (self.label)(state);
            let id = *index.entry(label.clone()).or_insert_with(|| {
                labels.push(label);
                states.push(state.clone());
                labels.len() - 1
            });
            if !starts.contains(&id) {
                starts.push(id);
            }
        }

        let mut next = 0;
        while next < states.len() {
            let from = next;
            next += 1;

            for name in 0..self.commands.len() + usize::from(self.with_step) {
                let before = states[from].clone();
                let state = match self.commands.get(name) {
                    Some(command) => R::handle(before, command.clone()).state,
                    None => R::step(before).state,
                };
                let label = (self.label)(&state);
                let to = match index.get(&label) {
                    Some(&to) => to,
                    None if labels.len() >= self.max_states => {
                        truncated = true;
                        continue;
                    }
                    None => {
                        labels.push(label.clone());
                        states.push(state);
                        index.insert(label, labels.len() - 1);
                        labels.len() - 1
                    }
                };
                if to != from || self.self_loops {
                    edges.push((from, to, name));
                }
            }
        }

        Graph {
            labels,
            states,
            starts,
            index,
            names,
            edges,
            truncated,
        }
    }
}

/// [`Diagram::reaching`] の結果: 到達できた各状態と、そこから目標に届くか。
#[non_exhaustive]
pub struct Reaching<S> {
    labels: Vec<String>,
    /// 表記から状態の番号を引く
    index: HashMap<String, usize>,
    states: Vec<S>,
    reach: Vec<bool>,
    edges: Vec<(usize, usize)>,
    /// 状態数の上限(`max_states`)で探索を打ち切ったか。真なら「届かない」は確かでない
    pub truncated: bool,
}

impl<S> Reaching<S> {
    /// 到達できた状態の数。
    pub fn state_count(&self) -> usize {
        self.labels.len()
    }

    /// 目標に届く状態の数(目標を満たす状態を含む)。
    pub fn reaching_count(&self) -> usize {
        self.reach.iter().filter(|r| **r).count()
    }

    /// 表記 `label` の状態から目標に届くか。探索で出会わなかった表記なら `None`。
    pub fn can_reach(&self, label: &str) -> Option<bool> {
        self.index.get(label).map(|&i| self.reach[i])
    }

    /// 到達できた状態と、そこから目標に届くか(見つけた順)。
    pub fn states(&self) -> impl Iterator<Item = (&str, &S, bool)> {
        self.labels
            .iter()
            .zip(&self.states)
            .zip(&self.reach)
            .map(|((l, s), r)| (l.as_str(), s, *r))
    }

    /// 探索した遷移(前の状態と後の状態。同じ組は1つ。自分への遷移は `self_loops` に従う)。
    /// 「詰みの局面からは詰みでない局面へ移らない」のように、遷移の前後で成り立つことを確かめるときに使う。
    pub fn transitions(&self) -> impl Iterator<Item = (&S, &S)> {
        let mut seen = std::collections::BTreeSet::new();
        self.edges
            .iter()
            .filter(move |e| seen.insert(**e))
            .map(|(f, t)| (&self.states[*f], &self.states[*t]))
    }

    /// 目標に届かない状態(詰み)の表記(見つけた順)。
    pub fn doomed(&self) -> impl Iterator<Item = &str> {
        self.states().filter(|(_, _, r)| !r).map(|(l, _, _)| l)
    }
}

/// コマンドを `Light { fuse: 1 }` のような `Debug` 表記から `Light fuse=1` に読みやすくする。
fn command_text<C: Debug>(command: C) -> String {
    let raw = format!("{command:?}");
    match raw.split_once(" { ") {
        Some((name, rest)) => {
            let args = rest
                .trim_end_matches(" }")
                .replace(": ", "=")
                .replace(", ", " ");
            format!("{name} {args}")
        }
        None => raw,
    }
}

/// 状態名(引用符の中)で壊れる文字を避ける。
fn escape(text: &str) -> String {
    text.replace('"', "'").replace('\n', " ")
}

/// 遷移名(`:` の後ろ)で壊れる文字を避ける。
fn escape_edge(text: &str) -> String {
    text.replace(['\n', ';'], " ").replace('"', "'")
}

#[cfg(test)]
mod tests {
    use super::*;
    use omochabox::Outcome;

    /// 3 → 2 → 1 → 0 と減るだけの最小のルール集合。
    struct Countdown;

    #[derive(Clone, Copy, Debug)]
    enum Cmd {
        Reset { to: u32 },
    }

    impl RuleSet for Countdown {
        type State = u32;
        type Event = ();
        type Command = Cmd;
        type Diag = ();
        const COMMANDS: &'static [omochabox::rule::CommandSpec] = &[];
        const ON_STEP: &'static [omochabox::rule::RuleOf<u32, ()>] = &[omochabox::rule::StepRule {
            name: "down",
            order: 1,
            apply: |n| Outcome::unchanged(n.saturating_sub(1)),
        }];
        fn handle(_: u32, Cmd::Reset { to }: Cmd) -> Outcome<u32, ()> {
            Outcome::unchanged(to)
        }
        fn command_name(_: &Cmd) -> &'static str {
            "reset"
        }
        fn parse_command(
            name: &str,
            _: &[&str],
        ) -> Result<Cmd, omochabox::rule::ParseCommandError> {
            Err(omochabox::rule::ParseCommandError::UnknownCommand(
                name.to_string(),
            ))
        }
        fn format_command(_: &Cmd) -> String {
            "reset".to_string()
        }
    }

    #[test]
    fn 到達できる状態と遷移を求めてmermaidにする() {
        let text = Diagram::<Countdown>::new()
            .start(2)
            .commands([Cmd::Reset { to: 1 }])
            .mermaid();
        assert_eq!(
            text,
            "stateDiagram-v2\n\
             \x20   state \"2\" as s0\n\
             \x20   state \"1\" as s1\n\
             \x20   state \"0\" as s2\n\
             \x20   [*] --> s0\n\
             \x20   s0 --> s1: Reset to=1, step\n\
             \x20   s1 --> s2: step\n\
             \x20   s2 --> s1: Reset to=1\n"
        );
    }

    #[test]
    fn 上限を超えたら打ち切って注記する() {
        let diagram = Diagram::<Countdown>::new().start(50).max_states(3);
        assert_eq!(diagram.state_count(), 3);
        assert!(diagram.mermaid().contains("打ち切りました"));
    }

    #[test]
    fn 自己ループは指定したときだけ描く() {
        let base = || Diagram::<Countdown>::new().start(0);
        assert!(!base().mermaid().contains("s0 --> s0"));
        assert!(base()
            .self_loops(true)
            .mermaid()
            .contains("s0 --> s0: step"));
    }

    #[test]
    fn 各状態から目標に届くかを求める() {
        let r = Diagram::<Countdown>::new().start(3).reaching(|n| *n == 1);
        assert_eq!(r.state_count(), 4);
        assert_eq!(r.reaching_count(), 3);
        assert_eq!(r.can_reach("2"), Some(true));
        assert_eq!(r.can_reach("0"), Some(false));
        assert_eq!(r.can_reach("9"), None);
        assert_eq!(r.doomed().collect::<Vec<_>>(), ["0"]);
        assert!(!r.truncated);
        // 1 に戻すコマンドがあれば、0 からも届く
        let r = Diagram::<Countdown>::new()
            .start(3)
            .commands([Cmd::Reset { to: 1 }])
            .reaching(|n| *n == 1);
        assert_eq!(r.doomed().count(), 0);
    }

    #[test]
    fn 探索した遷移を前後の状態で返す() {
        let r = Diagram::<Countdown>::new().start(3).reaching(|n| *n == 0);
        let t: Vec<(u32, u32)> = r.transitions().map(|(a, b)| (*a, *b)).collect();
        assert_eq!(t, [(3, 2), (2, 1), (1, 0)]);
    }
}
