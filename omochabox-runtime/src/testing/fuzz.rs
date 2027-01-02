//! Invariant tests with random command sequences and bots ([`Fuzz`]).

use omochabox::{__pick as pick, __tr as tr};
use std::collections::BTreeSet;
use std::fmt::{self, Debug, Write as _};

use omochabox::{Outcome, RuleSet, Status, StepRule, Traced};

use super::{Policy, Rng};
use crate::sync::fnv1a64;

type StartFn<'a, S> = Box<dyn FnMut(&mut Rng) -> S + 'a>;
type CheckFn<'a, C, S, E> = Box<dyn FnMut(Op<'_, C>, &S, &S, &[E]) -> Result<(), String> + 'a>;
type TraceFn<'a, S> = Box<dyn FnMut(&S) -> Vec<i64> + 'a>;
type OptionsFn<'a, S> = Box<dyn FnMut(&S) -> usize + 'a>;
type IgnoredFn<'a, E> = Box<dyn Fn(&[E]) -> bool + 'a>;
type ReachFn<'a, S> = Box<dyn FnMut(&S) -> String + 'a>;
type LabelInFn<'a, E, S> = Box<dyn Fn(&E, &S) -> Option<String> + 'a>;
type DiagFn<'a, D> = Box<dyn FnMut(&D) -> Result<(), String> + 'a>;

type OutcomeOf<R> = Outcome<<R as RuleSet>::State, <R as RuleSet>::Event>;
type RuleOf<R> = StepRule<<R as RuleSet>::State, OutcomeOf<R>>;
/// The result of applying and checking one operation.
type Applied<R> = Result<OutcomeOf<R>, Broken<<R as RuleSet>::State>>;

/// The kind of the last operation, passed to the invariant check ([`Fuzz::check_op`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Op<'a, C> {
    /// A command
    Command(&'a C),
    /// One `on_step` rule (`check_each_rule(true)`, the default). The value is the name of the rule
    Rule(&'static str),
    /// A whole step (`check_each_rule(false)`)
    Step,
}

/// An operation recorded for shrinking (a command or a step).
#[derive(Clone)]
enum Replay<C> {
    Command(C),
    Step,
}

/// How many times shrinking may replay the sequence (so that long sequences do not take too long).
const SHRINK_LIMIT: usize = 2_000;

/// A record of the operation that broke a check.
struct Broken<S> {
    /// The check that broke (empty for `check`, "diagnostic " for `check_diag`)
    what: &'static str,
    /// Why it broke
    message: String,
    /// A value to add after the reason (the diagnostic value, for `check_diag`)
    detail: String,
    /// The state before the operation
    before: S,
}

/// An invariant test with random command sequences.
pub struct Fuzz<'a, R: RuleSet> {
    seeds: Vec<u64>,
    steps: usize,
    /// The given probability (`None` for the default: 1/2 with `command`, 1/1 with `policy`)
    command_chance: Option<(u64, u64)>,
    /// Whether a bot (`policy`) is used
    uses_policy: bool,
    start: StartFn<'a, R::State>,
    command: Option<Box<dyn Policy<R> + 'a>>,
    cover_commands: bool,
    /// The commands left out of the check for commands that were never generated
    uncovered: Vec<&'static str>,
    check: Option<CheckFn<'a, R::Command, R::State, R::Event>>,
    determinism: bool,
    each_rule: bool,
    no_steps: bool,
    status: Option<fn(&R::State) -> Status>,
    /// Whether to check that generated commands round-trip through the one-line format
    round_trip: bool,
    /// The maximum number of commands within one step
    per_step: Option<usize>,
    /// Whether to shrink the sequence when an invariant breaks
    shrink: bool,
    /// The function that records values along the way (`trace`)
    trace: Option<TraceFn<'a, R::State>>,
    /// The number of options when choosing a command (`options`)
    options: Option<OptionsFn<'a, R::State>>,
    /// The function that decides from the events whether a command was rejected (`ignored`)
    ignored: Option<IgnoredFn<'a, R::Event>>,
    /// The label of a reached state (`reach`)
    reach: Option<ReachFn<'a, R::State>>,
    /// The function that makes a label from an event and the state right after it (`labeler_in`)
    labeler_in: Option<LabelInFn<'a, R::Event, R::State>>,
    /// The check of diagnostic values (`check_diag`)
    check_diag: Option<DiagFn<'a, R::Diag>>,
}

/// The result of running one seed.
#[non_exhaustive]
pub struct FuzzRun<R: RuleSet> {
    /// The seed
    pub seed: u64,
    /// The final state
    pub state: R::State,
    /// The final progress (if `#[rule(status)]` is declared, with or without `stop_on_finished`). The result label is
    /// [`FuzzRun::result`]; read the attributes and ranking of the ending (`attributes` / `ranking`) from here
    pub status: Option<Status>,
    /// The events, in order
    pub events: Vec<R::Event>,
    /// The operations as text (the Debug output of a command, or the name of a step rule)
    pub history: Vec<String>,
    /// The commands given, each with the number of steps taken before it (`@T` in a script), oldest first
    pub commands: Vec<(u64, R::Command)>,
    /// The total number of steps taken
    pub steps: u64,
    /// The values recorded by [`Fuzz::trace`] (at the start and after each step, or after each command with `no_steps`).
    /// Empty without `trace`. Read how the game went with [`Swing`](super::Swing)
    pub trace: Vec<Vec<i64>>,
    /// The number of options counted by [`Fuzz::options`] when each command was chosen (in the order of `commands`).
    /// Empty if not requested
    pub options: Vec<usize>,
    /// Whether each command was rejected, as decided by [`Fuzz::ignored`] (in the order of `commands`). Empty if not
    /// requested. Count how commands are used with [`Choices`](super::Choices)
    pub ignored: Vec<bool>,
    /// The hashes of the labels of reached states recorded by [`Fuzz::reach`] (without duplicates, ascending). Empty if not
    /// requested. Count how widely the states spread with [`Reach`](super::Reach)
    pub reached: Vec<u64>,
    /// The labels made by [`Fuzz::labeler_in`] (in the order they happened). Empty if not requested.
    /// [`Coverage::add_runs`](super::Coverage::add_runs) counts them
    pub labels: Vec<String>,
    /// The diagnostic value of each command (in the order of `commands`). `Diag::default()` for commands that do not return
    /// `Traced`
    pub diags: Vec<R::Diag>,
}

impl<'a, R> Default for Fuzz<'a, R>
where
    R: RuleSet,
    R::State: Clone + Debug + Default,
    R::Event: Clone + Debug,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, R> Fuzz<'a, R>
where
    R: RuleSet,
    R::State: Clone + Debug,
    R::Event: Clone + Debug,
{
    /// The defaults: seeds 1..=100, 100 moves per seed, commands and steps half and half, and an initial state of
    /// `R::State::default()`.
    pub fn new() -> Self
    where
        R::State: Default,
    {
        Self::from_start(|_| R::State::default())
    }

    /// Makes the initial state for each seed (for states without `Default`, or to vary the initial state too).
    pub fn from_start(start: impl FnMut(&mut Rng) -> R::State + 'a) -> Self {
        Self {
            seeds: (1..=100).collect(),
            steps: 100,
            command_chance: None,
            uses_policy: false,
            start: Box::new(start),
            command: None,
            cover_commands: false,
            uncovered: Vec::new(),
            check: None,
            determinism: true,
            each_rule: true,
            no_steps: false,
            status: None,
            round_trip: true,
            per_step: None,
            shrink: true,
            trace: None,
            options: None,
            ignored: None,
            reach: None,
            labeler_in: None,
            check_diag: None,
        }
    }

    /// The probability that a move is a command (the default unless given).
    fn chance(&self) -> (u64, u64) {
        self.command_chance
            .unwrap_or(if self.uses_policy { (1, 1) } else { (1, 2) })
    }

    /// The seeds to use.
    pub fn seeds(mut self, seeds: impl IntoIterator<Item = u64>) -> Self {
        self.seeds = seeds.into_iter().collect();
        self
    }

    /// The number of moves per seed (one move is one command or one step).
    ///
    /// This is not the number of steps (ticks): if commands have a probability of 1/2, about half of the moves are steps.
    /// Read the number of steps taken from [`FuzzRun::steps`](FuzzRun).
    pub fn steps(mut self, steps: usize) -> Self {
        self.steps = steps;
        self
    }

    /// The probability `num / den` that a move is a command (otherwise a step). The default is 1/2 with `command` and 1/1
    /// with `policy`, where a bot returning `None` makes a step.
    ///
    /// # Panics
    ///
    /// If `num > den` or `den == 0`.
    pub fn command_chance(mut self, num: u64, den: u64) -> Self {
        assert!(
            num <= den && den > 0,
            "{}",
            tr!(
                "the probability must be between 0 and 1",
                "確率は 0 以上 1 以下にしてください"
            )
        );
        self.command_chance = Some((num, den));
        self
    }

    /// A function that makes random commands. It can look at the current state (for example, to choose an existing id).
    ///
    /// `run` fails if a command was never generated, which catches commands you forgot to add.
    /// To play with a fixed procedure or a strategy, use [`Fuzz::policy`].
    pub fn command(mut self, command: impl FnMut(&mut Rng, &R::State) -> R::Command + 'a) -> Self {
        self.command = Some(Box::new(command));
        self.cover_commands = true;
        self.uses_policy = false;
        self
    }

    /// Names the commands (as in scripts) to leave out of the check for commands that were never generated (`command`).
    ///
    /// Use it for commands that cannot be issued from the starting position ([`Fuzz::from_start`]), such as `start` in a
    /// game that has already started. Check that they were used with [`super::Coverage`], together with another `Fuzz` or
    /// scripts. A name that is not in `COMMANDS` panics, to catch typos.
    ///
    /// # Panics
    ///
    /// If a name is not in `COMMANDS`.
    pub fn uncovered(mut self, names: impl IntoIterator<Item = &'static str>) -> Self {
        for name in names {
            assert!(
                R::COMMANDS.iter().any(|spec| spec.name == name),
                "{}",
                tr!(
                    "uncovered: there is no command `{name}` (COMMANDS: {:?})",
                    "uncovered: 「{name}」というコマンドはありません(COMMANDS: {:?})",
                    R::COMMANDS.iter().map(|s| s.name).collect::<Vec<_>>()
                )
            );
            self.uncovered.push(name);
        }
        self
    }

    /// Sets the bot ([`Policy`]) that chooses the commands. It replaces `command` (the last call wins).
    ///
    /// The bot chooses a command on every move (the default of `command_chance` is 1/1). If it returns `None`, the move is a
    /// step instead. Unlike `command`, this does not check that every command was generated, because a fixed procedure or a
    /// strategy normally uses only some of them.
    pub fn policy(mut self, policy: impl Policy<R> + 'a) -> Self {
        self.command = Some(Box::new(policy));
        self.cover_commands = false;
        self.uses_policy = true;
        self
    }

    /// Allows at most `n` commands within one step. After `n`, the game advances one step without asking the bot or the
    /// generating function (so no random numbers are drawn for it either).
    ///
    /// Use it in tick-based games to bring a bot closer to the speed of a person's hands: commands can come any number of
    /// times between steps, so without a limit a bot can make any number of moves in one tick. If you need a limit per seat,
    /// count in the bot. It does not go together with [`Fuzz::no_steps`], where there are no steps.
    ///
    /// # Panics
    ///
    /// If `n == 0`.
    pub fn commands_per_step(mut self, n: usize) -> Self {
        assert!(
            n > 0,
            "{}",
            tr!(
                "commands_per_step must be at least 1",
                "commands_per_step は 1 以上にしてください"
            )
        );
        self.per_step = Some(n);
        self
    }

    /// Uses no steps, for action-driven games. The bot chooses a command on every move (`command_chance` is not used), and
    /// the seed ends when it returns `None`.
    ///
    /// In a game where a command advances time and there are no `on_step` rules, a step would be an empty move.
    pub fn no_steps(mut self) -> Self {
        self.no_steps = true;
        self
    }

    /// An invariant. It receives the state before an operation, the state after it and its events, and returns the reason if
    /// it is broken. To check differently by the kind of operation (a command or a step), use [`Fuzz::check_op`].
    pub fn check(
        mut self,
        mut check: impl FnMut(&R::State, &R::State, &[R::Event]) -> Result<(), String> + 'a,
    ) -> Self {
        self.check = Some(Box::new(move |_, before, after, events| {
            check(before, after, events)
        }));
        self
    }

    /// An invariant like [`Fuzz::check`] that also receives the kind of the last operation ([`Op`]: a command, one rule or a
    /// whole step). Use it when what must hold depends on the operation, such as "a step while waiting for input does not
    /// change the state". The last call wins.
    pub fn check_op(
        mut self,
        check: impl FnMut(Op<'_, R::Command>, &R::State, &R::State, &[R::Event]) -> Result<(), String>
            + 'a,
    ) -> Self {
        self.check = Some(Box::new(check));
        self
    }

    /// Whether to run each seed twice and check that the results match (on by default).
    /// Turn it off only when you need to halve the time, such as for measurements.
    pub fn determinism(mut self, on: bool) -> Self {
        self.determinism = on;
        self
    }

    /// Stops a seed's sequence when the game ends (`Status::Finished`; declare the progress with `#[rule(status)]`).
    /// Going on after the end feeds pointless operations to a finished game. Leave this out if you also want to check what
    /// happens after the end (`GameOver` and so on). Either way, if the final state is finished, `FuzzRun::result` gives the
    /// result label.
    ///
    /// # Panics
    ///
    /// If the rule set does not declare `#[rule(status)]`.
    pub fn stop_on_finished(mut self) -> Self {
        assert!(
            R::HAS_STATUS,
            "{}",
            tr!(
                "stop_on_finished needs a rule set that declares #[rule(status)]",
                "stop_on_finished には、ルール集合で #[rule(status)] を宣言してください"
            )
        );
        self.status = Some(R::status);
        self
    }

    /// Whether to check that the generated or chosen commands round-trip through the one-line format of scripts and
    /// networking (on by default).
    ///
    /// It reads back `R::parse_line(&R::format_command(&c))` for each command and compares the `Debug` output with the
    /// original. It fails when the `Display` and `FromStr` of an argument type disagree, that is, when a value written in a
    /// script is read as a different one. Turn it off only when you need to save time, such as for measurements.
    pub fn round_trip(mut self, on: bool) -> Self {
        self.round_trip = on;
        self
    }

    /// Whether to shrink the sequence and add it to the failure message when an invariant breaks (on by default).
    ///
    /// From the sequence up to the broken operation (commands and steps), it removes operations as long as a check still
    /// breaks, and prints the short reproduction as a script (command lines and `step N`). It replays from the initial state
    /// of the same seed and checks only the invariants (`check` / `check_op`), without calling the bot or the generating
    /// function. The reason may differ from the original: any broken invariant counts as reproduced. With
    /// `stop_on_finished`, operations after the end are not replayed. It replays at most 2,000 times.
    /// The reproduction is made only on failure, so passing tests take no longer.
    pub fn shrink(mut self, on: bool) -> Self {
        self.shrink = on;
        self
    }

    /// Whether to check the invariant after each `on_step` rule within a step (on by default).
    ///
    /// With `false`, it is checked once after all of `ON_STEP` is applied: `before` of `check` is the state before the step,
    /// `events` are those of the whole step, and the operation appears in the history as `step`. Use it when your rules are
    /// split finely, such as deciding the turn and judging the winner, and you want to write an invariant per step that does
    /// not hold in the unfinished states between rules. Commands are always checked one by one.
    ///
    /// Checking each rule clones the state for each rule. If that is slow in a game with a large state (one that holds
    /// terrain, for example), `false` clones it only once per step.
    pub fn check_each_rule(mut self, on: bool) -> Self {
        self.each_rule = on;
        self
    }

    /// Records values along the way, for measurement. It calls `f(&state)` at the start and after each step (after each
    /// command with `no_steps`) and keeps the values in [`FuzzRun::trace`].
    ///
    /// The values are how far ahead each side or seat is (total health, score and so on; larger is better). What counts as
    /// being ahead is up to you. Count lead changes, the share of close games and so on with [`Swing`](super::Swing).
    ///
    /// ```ignore
    /// let runs = Fuzz::<Rules>::new()
    ///     .policy(Match::new(red, blue))
    ///     .trace(|s: &Battlefield| vec![s.strength(Team::Red), s.strength(Team::Blue)])
    ///     .stop_on_finished()
    ///     .run();
    /// let tally = Tally::of(&runs).swings(&runs, 10);
    /// ```
    pub fn trace(mut self, f: impl FnMut(&R::State) -> Vec<i64> + 'a) -> Self {
        self.trace = Some(Box::new(f));
        self
    }

    /// Records the number of options when choosing a command, for measurement. Each time the bot chooses a command, it calls
    /// `f(&state)` with the state before the choice and keeps the value in [`FuzzRun::options`]. What counts as an option
    /// (such as the number of possible moves in your game) is up to you. [`Choices`](super::Choices) gives the distribution.
    pub fn options(mut self, f: impl FnMut(&R::State) -> usize + 'a) -> Self {
        self.options = Some(Box::new(f));
        self
    }

    /// Decides from the events of a command whether it was rejected, for measurement (for example, whether an `Ignored`
    /// event came out). The results stay in [`FuzzRun::ignored`], and [`Choices`](super::Choices) gives the share of rejected
    /// commands.
    pub fn ignored(mut self, f: impl Fn(&[R::Event]) -> bool + 'a) -> Self {
        self.ignored = Some(Box::new(f));
        self
    }

    /// Records the states that were reached, for measurement. It calls `f(&state)` at the start and after each operation (a
    /// command or a step) and keeps the hash of the label (FNV-1a, 64 bits) in [`FuzzRun::reached`], without duplicates.
    /// Count the distinct states and how they grow with each run with [`Reach`](super::Reach).
    ///
    /// States with the same label count as the same state. To tell apart everything, use `|s| format!("{s:?}")`. To drop
    /// differences that do not matter to play (timers, the inside of the random generator), write out only what you want to
    /// keep (the same idea as [`Diagram::label`](crate::diagram::Diagram::label)).
    ///
    /// ```ignore
    /// let runs = Fuzz::<Rules>::from_start(start(2))
    ///     .policy(Builders)
    ///     .reach(|g: &Game| format!("{:?}", view(g, None)))
    ///     .run();
    /// println!("{}", Reach::of(&runs));
    /// ```
    pub fn reach(mut self, f: impl FnMut(&R::State) -> String + 'a) -> Self {
        self.reach = Some(Box::new(f));
        self
    }

    /// Makes a label from each event and the state right after it, and keeps it in [`FuzzRun::labels`]. Events for which it
    /// returns `None` are skipped. Use it for labels that the event alone does not decide, such as counting the reasons of
    /// `Ignored` per phase. [`Coverage::add_runs`](super::Coverage::add_runs) counts them; for scripts, pass the same
    /// function to [`Coverage::labeler_in`](super::Coverage::labeler_in).
    ///
    /// The labels are kept per run, so the second run of the determinism check does not double the counts (unlike counting
    /// into an outside variable in `check_op`).
    pub fn labeler_in(mut self, f: impl Fn(&R::Event, &R::State) -> Option<String> + 'a) -> Self {
        self.labeler_in = Some(Box::new(f));
        self
    }

    /// An invariant on the diagnostic value of commands (`diag` of `Traced`). It receives the value after each command and
    /// returns the reason if it is broken. As with `check`, a shrunk reproduction is added on failure.
    /// The values also stay in [`FuzzRun::diags`], for measurement.
    ///
    /// ```ignore
    /// Fuzz::<Rules>::new()
    ///     .command(random)
    ///     .check_diag(|d: &Diag| if d.triggers < LIMIT { Ok(()) } else { Err(format!("{} triggers", d.triggers)) })
    ///     .run();
    /// ```
    pub fn check_diag(mut self, f: impl FnMut(&R::Diag) -> Result<(), String> + 'a) -> Self {
        self.check_diag = Some(Box::new(f));
        self
    }

    /// Runs every seed. Panics if an invariant breaks.
    ///
    /// # Panics
    ///
    /// If an invariant, determinism or the round trip of a command (`round_trip`) breaks, or the generating function of
    /// `command` never made some command (except the staging ones and those in `uncovered`).
    pub fn run(&mut self) -> Vec<FuzzRun<R>> {
        let mut generated = BTreeSet::new();
        let seeds = self.seeds.clone();
        let runs = seeds
            .into_iter()
            .map(|seed| {
                let run = self.run_seed(seed, &mut generated);
                if self.determinism {
                    let again = self.run_seed(seed, &mut BTreeSet::new());
                    if let Err(message) = same_run(&run, &again) {
                        panic!(
                            "{}", tr!("determinism is broken: the same seed and the same sequence gave a different result\n\
                             seed={seed} {message}\n\
                             possible causes: the iteration order of HashMap/HashSet, reading the clock, outside randomness, \
                             mutable state outside the rules, or a command function that depends on more than the generator and the state", "決定論が崩れました: 同じシード・同じ操作列で結果が変わりました\n\
                             seed={seed} {message}\n\
                             原因の候補: HashMap/HashSet の反復順、時刻の取得、外部の乱数、\
                             ルール外の可変な状態、command の生成関数が乱数と状態以外に依存している"
                        ));
                    }
                }
                run
            })
            .collect();

        let chance = self.chance();
        let commands_used = self.no_steps || chance.0 > 0;
        if self.command.is_some() && self.cover_commands && commands_used {
            let missing: Vec<&str> = R::COMMANDS
                .iter()
                .filter(|spec| !spec.staging)
                .map(|spec| spec.name)
                .filter(|name| !generated.contains(name) && !self.uncovered.contains(name))
                .collect();
            assert!(
                missing.is_empty(),
                "{}", tr!("commands that were never generated by the random sequences: {missing:?}\n\
                 add them to the function passed to command (or leave them out with uncovered if the starting position does not allow them)", "ランダム操作列で一度も生成されなかったコマンドがあります: {missing:?}\n\
                 command に渡した生成関数に足してください(始めの局面から出せないなら uncovered で外す)"
            ));
        }
        runs
    }

    /// Tries the seeds in order and returns the first run that satisfies `wanted` (`None` if there is none).
    ///
    /// Use it to look for a seed for a script, such as one where the game is cleared or a critical hit happens.
    /// Each seed runs only once: determinism and missing commands are not checked, but invariants are.
    /// Turn the run into a script with [`FuzzRun::scenario`].
    pub fn find(&mut self, mut wanted: impl FnMut(&FuzzRun<R>) -> bool) -> Option<FuzzRun<R>> {
        let seeds = self.seeds.clone();
        seeds
            .into_iter()
            .map(|seed| self.run_seed(seed, &mut BTreeSet::new()))
            .find(|run| wanted(run))
    }

    fn run_seed(&mut self, seed: u64, generated: &mut BTreeSet<&'static str>) -> FuzzRun<R> {
        if let Some(policy) = &mut self.command {
            policy.reset(); // 状態を持つ遊び手を、シードごと・2回目の実行ごとに最初に戻す
        }
        let mut rng = Rng::new(seed);
        let mut state = (self.start)(&mut rng);
        let mut log = Log::new(tr!("start {state:?}", "開始 {state:?}"));
        let mut commands: Vec<(u64, R::Command)> = Vec::new();
        let mut steps = 0u64;
        let chance = self.chance();
        let mut since_step = 0usize;
        self.record_trace(&mut log, &state);
        self.record_reach(&mut log, &state);

        for step in 0..self.steps {
            if self.status.is_some_and(|f| f(&state).is_finished()) {
                break;
            }
            let at_limit = !self.no_steps && self.per_step.is_some_and(|n| since_step >= n);
            let chosen = match &mut self.command {
                Some(policy) if !at_limit && (self.no_steps || rng.chance(chance.0, chance.1)) => {
                    policy.choose(&mut rng, &state)
                }
                _ => None,
            };
            if chosen.is_none() && self.no_steps {
                break; // 行動駆動: 遊び手が手を選ばなければ終わり
            }
            let stepped = chosen.is_none();
            match chosen {
                Some(command) => {
                    let label = format!("{command:?}");
                    if self.round_trip {
                        check_round_trip::<R>(seed, step, &command, &label);
                    }
                    generated.insert(R::command_name(&command));
                    since_step += 1;
                    let staged = R::is_staging(&command);
                    let applied = self.apply_command(Some(&mut log), state, &command);
                    commands.push((steps, command));
                    state = match applied {
                        Ok(out) => self.after_op(&mut log, label, staged, out),
                        Err(broken) => {
                            let message = failed(broken, (seed, step, &label), &log.history);
                            self.fail(seed, replay_ops(&commands, steps), &message)
                        }
                    };
                }
                None => {
                    steps += 1;
                    since_step = 0;
                    for part in StepPart::<R>::all(self.each_rule) {
                        state = match self.apply_step(part, state) {
                            Ok(out) => {
                                self.after_op(&mut log, part.label().to_string(), false, out)
                            }
                            Err(broken) => {
                                let at = (seed, step, part.label());
                                let message = failed(broken, at, &log.history);
                                self.fail(seed, replay_ops(&commands, steps), &message)
                            }
                        };
                    }
                }
            }
            self.record_reach(&mut log, &state);
            if stepped || self.no_steps {
                self.record_trace(&mut log, &state);
            }
        }
        // 打ち切らない実行でも、`#[rule(status)]` があれば最後の進行の状態を残す
        let status = R::HAS_STATUS.then(|| R::status(&state));
        FuzzRun {
            seed,
            state,
            status,
            events: log.events,
            history: log.history,
            commands,
            steps,
            trace: log.trace,
            options: log.options,
            ignored: log.ignored,
            reached: log.reached.into_iter().collect(),
            labels: log.labels,
            diags: log.diags,
        }
    }

    /// Fails a run that broke an invariant, with a shrunk reproduction (if `shrink` is on).
    fn fail(&mut self, seed: u64, ops: Vec<Replay<R::Command>>, message: &str) -> ! {
        let shrunk = if self.shrink {
            self.shrink_ops(seed, ops)
        } else {
            String::new()
        };
        panic!("{message}{shrunk}");
    }

    /// After an operation: counts labels (`labeler_in`), tells the bot what happened (`Policy::observe`, or
    /// `observe_staged` after a staging command), adds to the history and the events, and returns the next state.
    fn after_op(
        &mut self,
        log: &mut Log<R>,
        label: String,
        staged: bool,
        out: OutcomeOf<R>,
    ) -> R::State {
        let Outcome { state, events, .. } = out;
        if let Some(f) = &self.labeler_in {
            log.labels
                .extend(events.iter().filter_map(|e| f(e, &state)));
        }
        if let Some(policy) = &mut self.command {
            if staged {
                policy.observe_staged(&state, &events);
            } else {
                policy.observe(&state, &events);
            }
        }
        log.events.extend(events);
        log.history.push(label);
        state
    }

    /// Records the reached state (if `reach` is set).
    fn record_reach(&mut self, log: &mut Log<R>, state: &R::State) {
        if let Some(f) = &mut self.reach {
            log.reached.insert(fnv1a64(f(state).as_bytes()));
        }
    }

    /// Records the values along the way (if `trace` is set).
    fn record_trace(&mut self, log: &mut Log<R>, state: &R::State) {
        if let Some(f) = &mut self.trace {
            log.trace.push(f(state));
        }
    }

    /// Applies a command and checks the invariants (`check_diag`, `check`). With `log`, records the number of options
    /// (`options`), whether it was rejected (`ignored`) and the diagnostic value (not passed when replaying to shrink).
    fn apply_command(
        &mut self,
        log: Option<&mut Log<R>>,
        state: R::State,
        command: &R::Command,
    ) -> Applied<R> {
        let available = match &mut self.options {
            Some(f) if log.is_some() => Some(f(&state)),
            _ => None,
        };
        // 前の状態は検査にだけ使う。検査がなければ複製しない
        let checked = self.check.is_some() || self.check_diag.is_some();
        let before = checked.then(|| state.clone());
        let Traced { outcome, diag } = R::handle_traced(state, command.clone());
        if let Some(before) = before {
            if let Some(Err(message)) = self.check_diag.as_mut().map(|f| f(&diag)) {
                return Err(Broken {
                    what: pick!("diagnostic ", "診断値の"),
                    message,
                    detail: tr!("\ndiagnostic value: {diag:?}", "\n診断値: {diag:?}"),
                    before,
                });
            }
            self.inspect(Op::Command(command), before, &outcome)?;
        }
        if let Some(log) = log {
            log.options.extend(available);
            if let Some(f) = &self.ignored {
                log.ignored.push(f(&outcome.events));
            }
            log.diags.push(diag);
        }
        Ok(outcome)
    }

    /// Applies one part of a step and checks the invariant (`check`).
    fn apply_step(&mut self, part: StepPart<R>, state: R::State) -> Applied<R> {
        let before = self.check.is_some().then(|| state.clone());
        let (op, out) = match part {
            StepPart::Rule(rule) => (Op::Rule(rule.name), (rule.apply)(state)),
            StepPart::Whole => (Op::Step, R::step(state)),
        };
        if let Some(before) = before {
            self.inspect(op, before, &out)?;
        }
        Ok(out)
    }

    /// Checks the invariant (`check`).
    fn inspect(
        &mut self,
        op: Op<'_, R::Command>,
        before: R::State,
        out: &OutcomeOf<R>,
    ) -> Result<(), Broken<R::State>> {
        match &mut self.check {
            Some(check) => check(op, &before, &out.state, &out.events).map_err(|message| Broken {
                what: "",
                message,
                detail: String::new(),
                before,
            }),
            None => Ok(()),
        }
    }
}

/// One part of a step: one `on_step` rule, or the whole step (`check_each_rule(false)`).
/// Each part is checked as soon as it is applied, so the rule after one that broke the invariant does not run.
enum StepPart<R: RuleSet> {
    Rule(&'static RuleOf<R>),
    Whole,
}

impl<R: RuleSet> Clone for StepPart<R> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<R: RuleSet> Copy for StepPart<R> {}

impl<R: RuleSet> StepPart<R> {
    /// The parts of a step, in the order to apply them.
    fn all(each_rule: bool) -> impl Iterator<Item = StepPart<R>> {
        let rules: &'static [RuleOf<R>] = if each_rule { R::ON_STEP } else { &[] };
        let whole = (!each_rule).then_some(StepPart::Whole);
        rules.iter().map(StepPart::Rule).chain(whole)
    }

    /// The operation as shown in the history
    fn label(self) -> &'static str {
        match self {
            StepPart::Rule(rule) => rule.name,
            StepPart::Whole => "step",
        }
    }
}

/// The message when an invariant breaks. `at` is (seed, move, operation).
fn failed<S: Debug>(
    broken: Broken<S>,
    (seed, step, label): (u64, usize, &str),
    history: &[String],
) -> String {
    let Broken {
        what,
        message,
        detail,
        before,
    } = broken;
    tr!(
        "the {what}invariant is broken: {message}{detail}\n\
         seed={seed} move={step} operation={label}\n\
         state before: {before:?}\n\
         history (oldest first, at most 30):\n{}",
        "{what}不変条件が崩れました: {message}{detail}\n\
         seed={seed} 手={step} 操作={label}\n\
         直前の状態: {before:?}\n\
         履歴(古い順、最大30件):\n{}",
        recent(history, 30)
    )
}

/// The record of one run (the history and events, and `trace` / `options` / `ignored` / `reach` / `labeler_in` for
/// measurement).
struct Log<R: RuleSet> {
    history: Vec<String>,
    events: Vec<R::Event>,
    trace: Vec<Vec<i64>>,
    options: Vec<usize>,
    ignored: Vec<bool>,
    reached: BTreeSet<u64>,
    labels: Vec<String>,
    diags: Vec<R::Diag>,
}

impl<R: RuleSet> Log<R> {
    fn new(start: String) -> Self {
        Log {
            history: vec![start],
            events: Vec::new(),
            trace: Vec::new(),
            options: Vec::new(),
            ignored: Vec::new(),
            reached: BTreeSet::new(),
            labels: Vec::new(),
            diags: Vec::new(),
        }
    }
}

impl<'a, R> Fuzz<'a, R>
where
    R: RuleSet,
    R::State: Clone + Debug,
    R::Event: Clone + Debug,
{
    /// Shrinks `ops`, the sequence up to the broken operation, and returns the text to add to the failure message.
    fn shrink_ops(&mut self, seed: u64, ops: Vec<Replay<R::Command>>) -> String {
        let original = ops.len();
        let mut budget = SHRINK_LIMIT;
        let Some((mut best, mut message)) = self.replay(seed, &ops) else {
            return pick!(
                "\n(shrinking: replaying did not reproduce the failure)",
                "\n(最小化: 流し直しても崩れが再現しませんでした)"
            )
            .to_string();
        };
        // 取り除く幅を半分ずつにしながら、崩れが残る限り取り除く(delta debugging の簡易版)
        let mut chunk = best.len() / 2;
        while chunk >= 1 && budget > 0 {
            let mut i = 0;
            let mut removed = false;
            while i < best.len() && budget > 0 {
                let end = (i + chunk).min(best.len());
                let candidate: Vec<Replay<R::Command>> =
                    best[..i].iter().chain(&best[end..]).cloned().collect();
                budget -= 1;
                match self.replay(seed, &candidate) {
                    Some((ops, m)) => {
                        best = ops;
                        message = m;
                        removed = true;
                    }
                    None => i += chunk,
                }
            }
            if !removed {
                chunk /= 2;
            }
        }
        let note = if budget == 0 {
            pick!(
                "; the replay limit was reached, so it may shrink further",
                "。流し直しの上限に達したので、まだ縮められるかもしれません"
            )
        } else {
            ""
        };
        tr!(
            "\nshrunk reproduction ({original} moves → {} moves{note}; from the initial state of seed={seed}):\n{}\
             failure of the shrunk reproduction: {message}", "\n最小化した再現手順({original} 手 → {} 手{note}。seed={seed} の初期状態から):\n{}\
             最小化した手順での崩れ: {message}",
            best.len(),
            replay_scenario::<R>(&best)
        )
    }

    /// Replays `ops` from the initial state of the same seed. If an invariant breaks, returns the sequence up to that
    /// operation and the reason.
    fn replay(
        &mut self,
        seed: u64,
        ops: &[Replay<R::Command>],
    ) -> Option<(Vec<Replay<R::Command>>, String)> {
        if self.check.is_none() && self.check_diag.is_none() {
            return None;
        }
        let mut rng = Rng::new(seed);
        let mut state = (self.start)(&mut rng);
        for (i, op) in ops.iter().enumerate() {
            if self.status.is_some_and(|f| f(&state).is_finished()) {
                return None;
            }
            match op {
                Replay::Command(command) => match self.apply_command(None, state, command) {
                    Ok(out) => state = out.state,
                    Err(broken) => {
                        let at = R::format_command(command);
                        let why = tr!("{} (operation: {at})", "{}(操作: {at})", broken.message);
                        return Some((ops[..=i].to_vec(), why));
                    }
                },
                Replay::Step => {
                    for part in StepPart::<R>::all(self.each_rule) {
                        state = match self.apply_step(part, state) {
                            Ok(out) => out.state,
                            Err(broken) => {
                                let at = match part {
                                    StepPart::Whole => "step".to_string(),
                                    StepPart::Rule(rule) => {
                                        tr!("step (rule {})", "step(ルール {})", rule.name)
                                    }
                                };
                                let why =
                                    tr!("{} (operation: {at})", "{}(操作: {at})", broken.message);
                                return Some((ops[..=i].to_vec(), why));
                            }
                        };
                    }
                }
            }
        }
        None
    }
}

/// Builds the sequence of operations from the recorded commands (with the steps taken before each) and the number of
/// steps.
fn replay_ops<C: Clone>(commands: &[(u64, C)], steps: u64) -> Vec<Replay<C>> {
    let mut ops = Vec::new();
    let mut tick = 0;
    for (at, command) in commands {
        ops.extend((tick..*at).map(|_| Replay::Step));
        ops.push(Replay::Command(command.clone()));
        tick = *at;
    }
    ops.extend((tick..steps).map(|_| Replay::Step));
    ops
}

/// Writes a shrunk sequence as a script (consecutive steps become `step N`).
fn replay_scenario<R: RuleSet>(ops: &[Replay<R::Command>]) -> String {
    let mut out = String::new();
    let mut pending = 0u64;
    let flush = |out: &mut String, pending: &mut u64| {
        if *pending > 0 {
            out.push_str(&format!("  step {pending}\n"));
            *pending = 0;
        }
    };
    for op in ops {
        match op {
            Replay::Command(c) => {
                flush(&mut out, &mut pending);
                out.push_str(&format!("  {}\n", R::format_command(c)));
            }
            Replay::Step => pending += 1,
        }
    }
    flush(&mut out, &mut pending);
    out
}

impl<R: RuleSet> FuzzRun<R> {
    /// The result label, if the final state is finished (with or without `stop_on_finished`). Use it to count win rates and
    /// so on. The same as [`Status::result`] of `status`
    pub fn result(&self) -> Option<&str> {
        self.status.as_ref().and_then(Status::result)
    }

    /// The history as text, one operation per line (for failure messages).
    pub fn history_text(&self) -> String {
        recent(&self.history, usize::MAX)
    }

    /// Writes the sequence as a script. Commands become `@T <command>`, where T is the number of steps before it (`@T` is
    /// omitted if T is the same as on the line before), and the steps left after the last command become `step N`.
    ///
    /// The initial state must be the default of scripts (`Default`): an initial state varied with `from_start` does not
    /// appear in the script.
    pub fn scenario(&self) -> String {
        let mut out = String::new();
        let mut tick = 0u64;
        for (at, command) in &self.commands {
            if *at != tick {
                out.push_str(&format!("@{at} "));
            }
            tick = *at;
            out.push_str(&R::format_command(command));
            out.push('\n');
        }
        if self.steps > tick {
            out.push_str(&format!("step {}\n", self.steps - tick));
        }
        out
    }
}

/// Checks that a command (`label` is its `Debug` output) round-trips through the one-line format. Panics if it does not.
fn check_round_trip<R: RuleSet>(seed: u64, step: usize, command: &R::Command, label: &str) {
    if let Err(message) = round_trip_error::<R>(command, label) {
        panic!(
            "{}",
            tr!(
                "{message}\nseed={seed} move={step} (to turn this off: Fuzz::round_trip(false))",
                "{message}\nseed={seed} 手={step}(止めるなら Fuzz::round_trip(false))"
            )
        );
    }
}

/// Writes a command in the one-line format (`format_command`), reads it back (`parse_line`), and checks that the value
/// is the same.
///
/// Values are compared by their `Debug` output. [`Fuzz`] does this automatically for the commands it generates, so use
/// this to check edge cases by hand (negative coordinates, strings with spaces and so on).
///
/// # Panics
///
/// If the value read back differs from the original, or cannot be read back.
pub fn assert_round_trip<R: RuleSet>(command: R::Command) {
    if let Err(message) = round_trip_error::<R>(&command, &format!("{command:?}")) {
        panic!("{message}");
    }
}

fn round_trip_error<R: RuleSet>(command: &R::Command, expected: &str) -> Result<(), String> {
    let line = R::format_command(command);
    let hint = pick!(
        "check that Display and FromStr of the argument types match each other",
        "引数の型の Display と FromStr が対になっているか確かめてください"
    );
    match R::parse_line(&line) {
        Ok(parsed) => {
            if shows_as(&parsed, expected) {
                Ok(())
            } else {
                Err(tr!(
                    "the command does not round-trip through the one-line format: reading `{line}` back gives a different value\n  original: {expected}\n  read back: {parsed:?}\n{hint}", "コマンドが1行の書式で往復できません: 「{line}」を読み直すと別の値になります\n  元: {expected}\n  読み直し: {parsed:?}\n{hint}"
                ))
            }
        }
        Err(e) => Err(tr!(
            "the command does not round-trip through the one-line format: cannot read `{line}` back: {e}\n  original: {expected}\n{hint}", "コマンドが1行の書式で往復できません: 「{line}」を読み直せません: {e}\n  元: {expected}\n{hint}"
        )),
    }
}

/// Compares two runs and returns the first place where they differ.
fn same_run<R>(a: &FuzzRun<R>, b: &FuzzRun<R>) -> Result<(), String>
where
    R: RuleSet,
    R::State: Debug,
    R::Event: Debug,
{
    if let Some(i) = first_diff(&a.history, &b.history) {
        return Err(tr!(
            "operation {i} differs\n  first run: {:?}\n  second run: {:?}",
            "{i}番目の操作が違います\n  1回目: {:?}\n  2回目: {:?}",
            a.history.get(i),
            b.history.get(i)
        ));
    }
    // 1件ずつ、使い回す文字列に書いて比べる(全部のイベントの表記を2回分持たない)
    let mut shown = String::new();
    for i in 0..a.events.len().max(b.events.len()) {
        let (x, y) = (a.events.get(i), b.events.get(i));
        if let (Some(x), Some(y)) = (x, y) {
            shown.clear();
            write!(shown, "{x:?}").expect("writing to a String does not fail");
            if shows_as(y, &shown) {
                continue;
            }
        }
        let text = |e: Option<&R::Event>| e.map(|e| format!("{e:?}"));
        return Err(tr!(
            "event {i} differs\n  first run: {:?}\n  second run: {:?}",
            "{i}番目のイベントが違います\n  1回目: {:?}\n  2回目: {:?}",
            text(x),
            text(y)
        ));
    }
    let state = format!("{:?}", a.state);
    if !shows_as(&b.state, &state) {
        return Err(tr!(
            "the final state differs\n  first run: {state}\n  second run: {:?}",
            "最後の状態が違います\n  1回目: {state}\n  2回目: {:?}",
            b.state
        ));
    }
    Ok(())
}

/// Whether the `Debug` output of a value equals `expected` (compares without building a string and stops at the first
/// difference).
fn shows_as<T: Debug>(value: &T, expected: &str) -> bool {
    struct Rest<'a>(&'a str);
    impl fmt::Write for Rest<'_> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            self.0 = self.0.strip_prefix(s).ok_or(fmt::Error)?;
            Ok(())
        }
    }
    let mut rest = Rest(expected);
    write!(rest, "{value:?}").is_ok() && rest.0.is_empty()
}

fn first_diff(a: &[String], b: &[String]) -> Option<usize> {
    (0..a.len().max(b.len())).find(|&i| a.get(i) != b.get(i))
}

fn recent(history: &[String], max: usize) -> String {
    let skip = history.len().saturating_sub(max);
    history[skip..]
        .iter()
        .map(|h| format!("  {h}"))
        .collect::<Vec<_>>()
        .join("\n")
}
