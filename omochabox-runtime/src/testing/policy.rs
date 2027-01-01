//! 遊び手([`Policy`])と、決まった手順([`Fixed`])・先読み([`Lookahead`])。

use omochabox::{Outcome, Reseed, RuleSet};

use super::Rng;

/// 遊び手: 状態を見て、次に与えるコマンドを選ぶ。
///
/// `None` は「今はコマンドを与えず、1ステップ進める」。乱数は渡された `Rng` だけから引くこと
/// (同じシードで同じ操作列になる=決定論のため)。ランダムに選ぶ関数
/// `FnMut(&mut Rng, &State) -> Command` は、そのまま遊び手として使える。
/// [`Fuzz::policy`](super::Fuzz::policy) に渡すと、不変条件テストの操作列を作る。
pub trait Policy<R: RuleSet> {
    /// 状態を見てコマンドを選ぶ。
    fn choose(&mut self, rng: &mut Rng, state: &R::State) -> Option<R::Command>;

    /// シードごとの実行の最初(決定論の確認で同じシードをもう一度流す前も)に呼ばれる。
    /// 状態を持つ遊び手は、ここで最初の状態に戻す。何も持たなければ既定のままでよい。
    fn reset(&mut self) {}

    /// 操作(コマンド1つ・ステップ)のたびに、起きた出来事と直後の状態を受け取る(`Fuzz` が呼ぶ)。
    /// 直前のイベントを見て選ぶ遊び手は、ここで覚えておく。既定は何もしない。
    /// 役割に見えるイベントだけを受け取るなら [`Seats`](super::Seats) を使う。
    fn observe(&mut self, state: &R::State, events: &[R::Event]) {
        let _ = (state, events);
    }

    /// 仕込みのコマンド(`#[rule(command, staging)]`)の後に、[`observe`](Policy::observe) の代わりに呼ばれる。
    /// 仕込みから出たイベントは審判だけのものなので、役割ごとの遊び手([`Seats`](super::Seats))には渡さない。
    /// 状態全体を見る遊び手は、既定(`observe` と同じ)のままでよい。
    fn observe_staged(&mut self, state: &R::State, events: &[R::Event]) {
        self.observe(state, events);
    }
}

impl<R, F> Policy<R> for F
where
    R: RuleSet,
    F: FnMut(&mut Rng, &R::State) -> R::Command,
{
    fn choose(&mut self, rng: &mut Rng, state: &R::State) -> Option<R::Command> {
        Some(self(rng, state))
    }
}

/// 決まった順にコマンドを与え、尽きたら(以後は)ステップだけ進める遊び手。シードごとに最初から。
pub struct Fixed<C> {
    commands: Vec<C>,
    next: usize,
}

impl<C> Fixed<C> {
    /// 与えるコマンドの列(先頭から1手ずつ)。
    pub fn new(commands: impl IntoIterator<Item = C>) -> Self {
        Self {
            commands: commands.into_iter().collect(),
            next: 0,
        }
    }
}

impl<R: RuleSet> Policy<R> for Fixed<R::Command> {
    fn choose(&mut self, _rng: &mut Rng, _state: &R::State) -> Option<R::Command> {
        let command = self.commands.get(self.next).cloned();
        self.next += 1;
        command
    }

    fn reset(&mut self) {
        self.next = 0;
    }
}

impl<C> Fixed<C> {
    /// 決まった手順を与え終えたら、`policy` に任せる遊び手にする。
    ///
    /// 開始のコマンド(`start veteran 1` など)で局面を作ってから遊び手で遊ぶとき、`Fuzz::new()`
    /// (初期状態は `Default`)から始められるので、[`FuzzRun::scenario`](super::FuzzRun::scenario) がそのまま台本になる
    /// (`from_start` で作った局面は台本に書けない)。
    ///
    /// ```ignore
    /// let runs = Fuzz::<Rules>::new()
    ///     .policy(Fixed::new([Command::Start { seed: 1 }]).then(Builder::new()))
    ///     .stop_on_finished()
    ///     .run();
    /// print!("{}", runs[0].scenario());
    /// ```
    pub fn then<P>(self, policy: P) -> Then<C, P> {
        Then {
            first: self,
            rest: policy,
        }
    }
}

/// 決まった手順の後を遊び手に任せる遊び手([`Fixed::then`])。
pub struct Then<C, P> {
    first: Fixed<C>,
    rest: P,
}

impl<R: RuleSet, P: Policy<R>> Policy<R> for Then<R::Command, P> {
    fn choose(&mut self, rng: &mut Rng, state: &R::State) -> Option<R::Command> {
        if self.first.next < self.first.commands.len() {
            <Fixed<R::Command> as Policy<R>>::choose(&mut self.first, rng, state)
        } else {
            self.rest.choose(rng, state)
        }
    }

    fn reset(&mut self) {
        <Fixed<R::Command> as Policy<R>>::reset(&mut self.first);
        self.rest.reset();
    }

    fn observe(&mut self, state: &R::State, events: &[R::Event]) {
        self.rest.observe(state, events);
    }

    fn observe_staged(&mut self, state: &R::State, events: &[R::Event]) {
        self.rest.observe_staged(state, events);
    }
}

/// 先読み: 状態を複製し、コマンドとステップを試して先の状態を見る、遊び手のための補助。
///
/// ルールは純粋関数で状態は値なので、遊び手は今の状態の写しで好きなだけ先を試せる。ただし状態には
/// 乱数も入っているので、そのまま複製すると**乱数の未来まで見える**(敵がどこに撃つか・次に何を引くか)。
/// 人には見えない情報で選ぶことになり、遊び手の結果が人の結果の代わりにならない。
///
/// - [`Lookahead::new`] は乱数ごと複製する(未来が見える)。乱数を使わないゲーム、または比べる対照用
/// - [`Lookahead::reseeded`] はルール集合の [`Reseed`] で、写しの乱数を `seed` の乱数に入れ替える
///   (未来は見えず、同じ分布から引いた別の未来で試す)
///
/// `seed` は遊び手に渡された `Rng` から引く(決定論を保つ)。**1手の候補どうしは同じ `seed` で比べる**
/// (候補ごとに引き直すと、候補の良し悪しより乱数の当たり外れで選ぶことになる)。
/// 未来の当たり外れをならしたいときは、シードを何本か引いてそれぞれで試し、結果を合わせる。
///
/// ```ignore
/// fn choose(&mut self, rng: &mut Rng, state: &State) -> Option<Command> {
///     let seed = rng.next_u64(); // この手の候補で共通
///     candidates().into_iter().max_by_key(|&c| {
///         let mut look = Lookahead::<Rules>::reseeded(state, seed);
///         look.command(c.clone()).steps(24);
///         score(look.state())
///     })
/// }
/// ```
pub struct Lookahead<R: RuleSet> {
    state: Option<R::State>,
    events: Vec<R::Event>,
    steps: u64,
}

impl<R: RuleSet> Lookahead<R>
where
    R::State: Clone,
{
    /// 状態を乱数ごと複製する(乱数の未来が見える)。
    pub fn new(state: &R::State) -> Self {
        Self::from_state(state.clone())
    }

    /// 状態を複製し、乱数を `seed` の乱数に入れ替える(乱数の未来は見えない)。
    pub fn reseeded(state: &R::State, seed: u64) -> Self
    where
        R: Reseed,
    {
        let mut state = state.clone();
        R::reseed(&mut state, seed);
        Self::from_state(state)
    }
}

impl<R: RuleSet> Lookahead<R> {
    /// 状態をそのまま(複製せず)受け取る。
    pub fn from_state(state: R::State) -> Self {
        Self {
            state: Some(state),
            events: Vec::new(),
            steps: 0,
        }
    }

    fn apply(&mut self, f: impl FnOnce(R::State) -> Outcome<R::State, R::Event>) {
        let state = self.state.take().expect("状態は常にある");
        let out = f(state);
        self.events.extend(out.events);
        self.state = Some(out.state);
    }

    /// コマンドを1つ適用する。
    pub fn command(&mut self, command: R::Command) -> &mut Self {
        self.apply(|s| R::handle(s, command));
        self
    }

    /// 1ステップ進める(`ON_STEP` を順に適用する)。
    pub fn step(&mut self) -> &mut Self {
        self.apply(R::step);
        self.steps += 1;
        self
    }

    /// `n` ステップ進める。
    pub fn steps(&mut self, n: u64) -> &mut Self {
        for _ in 0..n {
            self.step();
        }
        self
    }

    /// 条件が真になるか、`max` ステップ進めるまで1ステップずつ進める。真になったら `true`。
    /// 条件は各ステップの後の状態と、そこまでに起きたイベント(先読みの始めから)で判定する。
    pub fn step_until(
        &mut self,
        max: u64,
        mut done: impl FnMut(&R::State, &[R::Event]) -> bool,
    ) -> bool {
        for _ in 0..max {
            self.step();
            if done(self.state(), &self.events) {
                return true;
            }
        }
        false
    }

    /// 今の(試した先の)状態。
    #[allow(clippy::missing_panics_doc)] // 状態は常にある(操作の間だけ取り出す)
    pub fn state(&self) -> &R::State {
        self.state.as_ref().expect("状態は常にある")
    }

    /// 先読みの始めから起きたイベント(起きた順)。
    pub fn events(&self) -> &[R::Event] {
        &self.events
    }

    /// 先読みで進めたステップ数。
    pub fn steps_taken(&self) -> u64 {
        self.steps
    }

    /// 試した先の状態を取り出す。
    #[allow(clippy::missing_panics_doc)] // 状態は常にある(操作の間だけ取り出す)
    pub fn into_state(mut self) -> R::State {
        self.state.take().expect("状態は常にある")
    }
}
