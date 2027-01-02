//! Generates state diagrams (Mermaid).
//!
//! Rules are pure functions, so trying every given command and a step from the initial state finds the reachable
//! states and transitions mechanically. The result is printed as a Mermaid `stateDiagram-v2`. When the rules change,
//! so does the diagram, so it never goes out of date.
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
//! - Two states are the same if `label` returns the same string for them. By default it is the `Debug` output, which
//!   shows everything in the state. Dropping differences you do not want in the diagram (timers and so on) in `label`
//!   keeps the number of states small and the diagram readable
//! - Operations that do not change the state (self loops) are not drawn by default (`self_loops(true)` draws them)
//! - A step is one transition labeled `step`: the result of applying all of `ON_STEP` in `order`
//! - When there are more than `max_states` states, the search stops and the diagram ends with a note
//! - Rules that depend on randomness or time also work, within the given commands and deterministic rules

use omochabox::__tr as tr;
use std::collections::HashMap;
use std::fmt::Debug;

use omochabox::RuleSet;

type LabelFn<'a, S> = Box<dyn Fn(&S) -> String + 'a>;

/// Generates state diagrams.
pub struct Diagram<'a, R: RuleSet> {
    starts: Vec<R::State>,
    commands: Vec<R::Command>,
    label: LabelFn<'a, R::State>,
    max_states: usize,
    self_loops: bool,
    with_step: bool,
}

/// The result of the search.
struct Graph<S> {
    labels: Vec<String>,
    /// The states (in the order of `labels`; for states with the same label, the first one found)
    states: Vec<S>,
    starts: Vec<usize>,
    /// Looks up the index of a state from its label
    index: HashMap<String, usize>,
    /// The names of the transitions (in the order of the commands, with `step` last)
    names: Vec<String>,
    /// (from, to, index of the transition name), in the order they were made.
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
    /// Labels states with `Debug`, stops at 200 states, draws `step` transitions and leaves out self loops.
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
    /// A starting point of the search (an initial state). Can be called more than once.
    pub fn start(mut self, state: R::State) -> Self {
        self.starts.push(state);
        self
    }

    /// The commands to try in each state. For a command with arguments, list one per value you want to try.
    pub fn commands(mut self, commands: impl IntoIterator<Item = R::Command>) -> Self {
        self.commands.extend(commands);
        self
    }

    /// The label, and therefore the identity, of a state. States with the same string become one in the diagram.
    pub fn label(mut self, label: impl Fn(&R::State) -> String + 'a) -> Self {
        self.label = Box::new(label);
        self
    }

    /// The maximum number of states to search.
    pub fn max_states(mut self, max: usize) -> Self {
        self.max_states = max.max(1);
        self
    }

    /// Draws operations that do not change the state as arrows back to the same state.
    pub fn self_loops(mut self, yes: bool) -> Self {
        self.self_loops = yes;
        self
    }

    /// Whether to draw the transitions of a step (all of `ON_STEP`).
    pub fn steps(mut self, yes: bool) -> Self {
        self.with_step = yes;
        self
    }

    /// The number of reachable states (to check before the search is cut off).
    pub fn state_count(&self) -> usize {
        self.explore().labels.len()
    }

    /// Finds out, for each reachable state, whether some number of commands and steps can reach a state that satisfies
    /// `goal`.
    ///
    /// Use it to check dead ends exhaustively: positions from which no operation can lead to a win. The search is the one
    /// for the diagram: `label` decides which states are the same, and `commands` and `steps` what to try. If the search
    /// was cut off (`max_states`), what lies beyond is unknown, and [`Reaching::truncated`] is true.
    ///
    /// ```ignore
    /// let r = Diagram::<Rules>::new()
    ///     .start(endgame())
    ///     .commands(all_commands())
    ///     .label(|s| format!("{:?}", key(s)))   // drop differences that do not matter to play
    ///     .max_states(200_000)
    ///     .reaching(|s| s.won);
    /// assert!(!r.truncated);
    /// // Is the game's own dead-end check sound? (a position it calls dead really cannot reach the goal)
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

    /// Returns a Mermaid `stateDiagram-v2`.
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
            out.push_str(&tr!(
                "    %% the search stopped at {} states\n",
                "    %% 状態が {} 件に達したため探索を打ち切りました\n",
                self.max_states
            ));
        }
        out
    }

    /// Collects the reachable states and transitions, breadth first.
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

/// The result of [`Diagram::reaching`]: each reachable state, and whether it can reach the goal.
#[non_exhaustive]
pub struct Reaching<S> {
    labels: Vec<String>,
    /// Looks up the index of a state from its label
    index: HashMap<String, usize>,
    states: Vec<S>,
    reach: Vec<bool>,
    edges: Vec<(usize, usize)>,
    /// Whether the search was cut off at the maximum number of states (`max_states`). If true, "cannot reach" is not
    /// certain
    pub truncated: bool,
}

impl<S> Reaching<S> {
    /// The number of reachable states.
    pub fn state_count(&self) -> usize {
        self.labels.len()
    }

    /// The number of states that can reach the goal (including those that satisfy it).
    pub fn reaching_count(&self) -> usize {
        self.reach.iter().filter(|r| **r).count()
    }

    /// Whether the state labeled `label` can reach the goal. `None` if the search never met that label.
    pub fn can_reach(&self, label: &str) -> Option<bool> {
        self.index.get(label).map(|&i| self.reach[i])
    }

    /// The reachable states, and whether each can reach the goal (in the order found).
    pub fn states(&self) -> impl Iterator<Item = (&str, &S, bool)> {
        self.labels
            .iter()
            .zip(&self.states)
            .zip(&self.reach)
            .map(|((l, s), r)| (l.as_str(), s, *r))
    }

    /// The transitions that were searched (the state before and the state after; each pair once, and transitions to the
    /// same state according to `self_loops`). Use it to check what must hold across a transition, such as "a dead
    /// position never leads to one that is not dead".
    pub fn transitions(&self) -> impl Iterator<Item = (&S, &S)> {
        let mut seen = std::collections::BTreeSet::new();
        self.edges
            .iter()
            .filter(move |e| seen.insert(**e))
            .map(|(f, t)| (&self.states[*f], &self.states[*t]))
    }

    /// The labels of the states that cannot reach the goal (dead ends), in the order found.
    pub fn doomed(&self) -> impl Iterator<Item = &str> {
        self.states().filter(|(_, _, r)| !r).map(|(l, _, _)| l)
    }
}

/// Turns the `Debug` output of a command, such as `Light { fuse: 1 }`, into the more readable `Light fuse=1`.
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

/// Avoids characters that break a state name (inside quotes).
fn escape(text: &str) -> String {
    text.replace('"', "'").replace('\n', " ")
}

/// Avoids characters that break a transition name (after `:`).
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
        omochabox::Lang::En.set();
        let diagram = Diagram::<Countdown>::new().start(50).max_states(3);
        assert_eq!(diagram.state_count(), 3);
        assert!(diagram.mermaid().contains("stopped"));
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
