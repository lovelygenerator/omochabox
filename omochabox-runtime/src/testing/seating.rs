//! 3人以上の作戦の総当たり([`Seating`]): 席ごとに作戦を割り当てた卓を流し、作戦ごとの1位率・平均順位、
//! 席ごとの1位率(席順の偏り)、2人ずつの比べ([`Matchup`])を数える。

use std::fmt;

use omochabox::{RuleSet, Status};

use super::{FuzzRun, Matchup, Side};

/// 1回の卓の順位: 上位から並べた席の番号(0始まり)の組。同順位は同じ組。
pub type Placing = Vec<Vec<usize>>;

/// 1位の分け合いを整数で数える単位(1〜16 人の同順位で割り切れる)。
const SHARE: u64 = 720_720;

/// 作戦ごと・席ごとの集計。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Count {
    /// 出た回数
    games: u64,
    /// 1位の数(同順位は分け合う。`SHARE` 単位)
    wins: u64,
    /// 順位の合計の2倍(同順位は平均の順位。1位 = 1)
    places2: u64,
}

impl Count {
    fn win_rate(&self) -> Option<i64> {
        (self.games > 0).then(|| (self.wins * 1000 / (SHARE * self.games)) as i64)
    }

    fn mean_place_x100(&self) -> Option<i64> {
        (self.games > 0).then(|| (self.places2 * 50 / self.games) as i64)
    }
}

/// 3人以上の卓での作戦の総当たり。席ごとに作戦を割り当てた並び(lineup)で卓を流し、順位を足していく。
///
/// - 作戦ごとの1位率(同順位は分け合う)と平均順位。公平なら1位率は 1/席の数
/// - 席ごとの1位率(作戦によらない席順の偏り)
/// - 2人ずつの比べ: 同じ卓の2つの席の順位を比べた [`Matchup`](行 = 前の席の作戦。順位が上なら勝ち)。
///   支配される作戦・三すくみはこれで見る
///
/// 数えるのは事実だけで、どの値を良しとするかは決めない。2つの陣営の対戦は [`Matchup`] を直接使う。`pairwise` の表示の「先の陣営の勝率」は、前の席が後の席より上だった割合。
///
/// ```ignore
/// let names = ["builder", "random"];
/// let seats = ["p1", "p2", "p3", "p4"];
/// let table = Seating::play(&names, seats.len(), Seating::every_lineup(2, 4), |lineup| {
///     Fuzz::<Rules>::from_start(start(4))
///         .policy(Lineup::new(lineup))
///         .stop_on_finished()
///         .run()
///         .iter()
///         .map(|r| Seating::placing(r, &seats))
///         .collect::<Vec<_>>()
/// });
/// println!("{table}");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seating {
    names: Vec<String>,
    strategies: Vec<Count>,
    seats: Vec<Count>,
    pairwise: Matchup,
    games: u64,
}

impl Seating {
    /// 空の集計(作戦の名前の並びと席の数)。
    pub fn new<S: AsRef<str>>(names: &[S], seats: usize) -> Self {
        Seating {
            names: names.iter().map(|s| s.as_ref().to_string()).collect(),
            strategies: vec![Count::default(); names.len()],
            seats: vec![Count::default(); seats],
            pairwise: Matchup::new(names),
            games: 0,
        }
    }

    /// 並び `lineups` のそれぞれで `play(並び)` を流し、返った順位を足す。並びは席ごとの作戦の番号。
    pub fn play<S, I>(
        names: &[S],
        seats: usize,
        lineups: impl IntoIterator<Item = Vec<usize>>,
        mut play: impl FnMut(&[usize]) -> I,
    ) -> Self
    where
        S: AsRef<str>,
        I: IntoIterator<Item = Placing>,
    {
        let mut table = Seating::new(names, seats);
        for lineup in lineups {
            for placing in play(&lineup) {
                table.add(&lineup, &placing);
            }
        }
        table
    }

    /// 作戦 `strategies` 個を席 `seats` 個に割り当てるすべての並び(重複あり。作戦の数の席の数乗)。
    pub fn every_lineup(strategies: usize, seats: usize) -> Vec<Vec<usize>> {
        let mut all = vec![Vec::new()];
        for _ in 0..seats {
            all = all
                .into_iter()
                .flat_map(|l| {
                    (0..strategies).map(move |s| {
                        let mut l = l.clone();
                        l.push(s);
                        l
                    })
                })
                .collect();
        }
        all
    }

    /// 基準の作戦 `baseline` だけの並びと、ほかの作戦を1人だけ各席に置いた並び(残りは基準)。
    /// 並びの数が少ない(1 + (作戦の数 − 1) × 席の数)。
    pub fn against(strategies: usize, seats: usize, baseline: usize) -> Vec<Vec<usize>> {
        let mut all = vec![vec![baseline; seats]];
        for s in (0..strategies).filter(|s| *s != baseline) {
            for seat in 0..seats {
                let mut l = vec![baseline; seats];
                l[seat] = s;
                all.push(l);
            }
        }
        all
    }

    /// 決着の順位([`Status::ranked`])から順位を作る。`seats` は席の役割の名前(席の順)。
    /// 順位にない席は最後の組にまとめ、決着していなければ全員同順位。
    pub fn placing_of(status: Option<&Status>, seats: &[&str]) -> Placing {
        let ranking = match status {
            Some(Status::Finished { ranking, .. }) => ranking.as_slice(),
            _ => &[],
        };
        let mut placing: Placing = ranking
            .iter()
            .map(|group| {
                group
                    .iter()
                    .filter_map(|name| seats.iter().position(|s| s == name))
                    .collect::<Vec<_>>()
            })
            .filter(|g| !g.is_empty())
            .collect();
        let rest: Vec<usize> = (0..seats.len())
            .filter(|i| !placing.iter().any(|g| g.contains(i)))
            .collect();
        if !rest.is_empty() {
            placing.push(rest);
        }
        placing
    }

    /// [`Seating::placing_of`] を実行の最後の進行の状態に当てる。
    pub fn placing<R: RuleSet>(run: &FuzzRun<R>, seats: &[&str]) -> Placing {
        Seating::placing_of(run.status.as_ref(), seats)
    }

    /// 1回の卓を足す。`lineup` は席ごとの作戦の番号、`placing` はその卓の順位。
    pub fn add(&mut self, lineup: &[usize], placing: &Placing) -> &mut Self {
        self.games += 1;
        let mut rank = vec![usize::MAX; lineup.len()];
        let mut position = 1;
        for (r, group) in placing.iter().enumerate() {
            let size = group.len() as u64;
            for &seat in group.iter().filter(|s| **s < lineup.len()) {
                rank[seat] = r;
                let win = if r == 0 { SHARE / size } else { 0 };
                // 同順位の組の平均の順位の2倍: 2 × 先頭 + (人数 − 1)
                let places2 = 2 * position + size - 1;
                for count in [&mut self.strategies[lineup[seat]], &mut self.seats[seat]] {
                    count.games += 1;
                    count.wins += win;
                    count.places2 += places2;
                }
            }
            position += size;
        }
        for i in 0..lineup.len() {
            for j in (i + 1)..lineup.len() {
                let side = match rank[i].cmp(&rank[j]) {
                    std::cmp::Ordering::Less => Side::First,
                    std::cmp::Ordering::Greater => Side::Second,
                    std::cmp::Ordering::Equal => Side::Draw,
                };
                self.pairwise.add(lineup[i], lineup[j], side);
            }
        }
        self
    }

    /// 卓の数。
    pub fn games(&self) -> u64 {
        self.games
    }

    /// 作戦の名前。
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// 作戦 `s` が出た回数(席の数で数える。1つの卓に2人いれば2)。
    pub fn appearances(&self, s: usize) -> u64 {
        self.strategies[s].games
    }

    /// 作戦 `s` の1位率(千分率。同順位は分け合う)。出ていなければ `None`。
    pub fn win_rate(&self, s: usize) -> Option<i64> {
        self.strategies[s].win_rate()
    }

    /// 作戦 `s` の平均順位の 100 倍(1位 = 100。同順位は平均の順位)。出ていなければ `None`。
    pub fn mean_place_x100(&self, s: usize) -> Option<i64> {
        self.strategies[s].mean_place_x100()
    }

    /// 席 `seat`(0始まり)の1位率(千分率。作戦によらない席順の偏り)。
    pub fn seat_rate(&self, seat: usize) -> Option<i64> {
        self.seats[seat].win_rate()
    }

    /// 2人ずつの比べ(行 = 前の席の作戦。順位が上なら勝ち、同順位は引き分け)。
    pub fn pairwise(&self) -> &Matchup {
        &self.pairwise
    }
}

fn percent(rate: Option<i64>) -> String {
    rate.map_or_else(|| "-".to_string(), |r| format!("{}.{}%", r / 10, r % 10))
}

fn place(x100: Option<i64>) -> String {
    x100.map_or_else(
        || "-".to_string(),
        |p| format!("{}.{:02}", p / 100, p % 100),
    )
}

impl fmt::Display for Seating {
    /// 作戦ごとの出場・1位率・平均順位、席ごとの1位率、2人ずつの比べ。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.seats.len();
        let fair = (n > 0).then(|| 1000 / n as i64);
        writeln!(
            f,
            "{} 卓・{n} 席(公平なら1位率 {})",
            self.games,
            percent(fair)
        )?;
        let width = self
            .names
            .iter()
            .map(|s| s.chars().count())
            .max()
            .unwrap_or(0)
            .max(6);
        for (s, name) in self.names.iter().enumerate() {
            writeln!(
                f,
                "{name:width$} 出場 {:>6} / 1位率 {:>6} / 平均順位 {}",
                self.appearances(s),
                percent(self.win_rate(s)),
                place(self.mean_place_x100(s))
            )?;
        }
        let seats: Vec<String> = (0..n)
            .map(|i| format!("{} {}", i + 1, percent(self.seat_rate(i))))
            .collect();
        writeln!(f, "席ごとの1位率: {}", seats.join(" / "))?;
        writeln!(f, "2人ずつの比べ(行 = 前の席の作戦。順位が上なら勝ち):")?;
        write!(f, "{}", self.pairwise)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 並びはすべての割り当てと基準に1人ずつ置いたものを作れる() {
        assert_eq!(Seating::every_lineup(2, 3).len(), 8);
        assert_eq!(
            Seating::every_lineup(2, 2),
            vec![vec![0, 0], vec![0, 1], vec![1, 0], vec![1, 1]]
        );
        assert_eq!(
            Seating::against(3, 2, 0),
            vec![vec![0, 0], vec![1, 0], vec![0, 1], vec![2, 0], vec![0, 2]]
        );
    }

    #[test]
    fn 順位は決着の順位から作り_未決着は全員同順位() {
        let seats = ["p1", "p2", "p3"];
        let done = Status::finished("p2_win").ranked([vec!["p2"], vec!["p1", "p3"]]);
        assert_eq!(
            Seating::placing_of(Some(&done), &seats),
            vec![vec![1], vec![0, 2]]
        );
        // 順位にない席は最後にまとめる
        let partial = Status::finished("p3_win").ranked([["p3"]]);
        assert_eq!(
            Seating::placing_of(Some(&partial), &seats),
            vec![vec![2], vec![0, 1]]
        );
        assert_eq!(Seating::placing_of(None, &seats), vec![vec![0, 1, 2]]);
    }

    #[test]
    fn 一位率は同順位で分け合い_平均順位は同順位の平均() {
        let mut t = Seating::new(&["a", "b"], 3);
        // a が単独1位、b 2人が同順位で2位(順位 2.5)
        t.add(&[0, 1, 1], &vec![vec![0], vec![1, 2]]);
        // 3人同順位
        t.add(&[0, 1, 1], &vec![vec![0, 1, 2]]);
        assert_eq!(t.games(), 2);
        assert_eq!(t.appearances(0), 2);
        assert_eq!(t.appearances(1), 4);
        assert_eq!(t.win_rate(0), Some(666)); // (1 + 1/3) / 2
        assert_eq!(t.win_rate(1), Some(166)); // (0 + 0 + 1/3 + 1/3) / 4
        assert_eq!(t.mean_place_x100(0), Some(150)); // (1 + 2) / 2
        assert_eq!(t.mean_place_x100(1), Some(225)); // (2.5 + 2.5 + 2 + 2) / 4
        assert_eq!(t.seat_rate(0), Some(666));
    }

    #[test]
    fn 二人ずつの比べは同じ卓の席の順位を前の席から見て数える() {
        let mut t = Seating::new(&["a", "b"], 3);
        // 席1 = b(2位)、席2 = a(1位)、席3 = b(3位)
        t.add(&[1, 0, 1], &vec![vec![1], vec![0], vec![2]]);
        let m = t.pairwise();
        // 席1(b) 対 席2(a): a が上 → (b, a) の負け
        assert_eq!(m.record(1, 0).losses, 1);
        // 席1(b) 対 席3(b): 前の席が上
        assert_eq!(m.record(1, 1).wins, 1);
        // 席2(a) 対 席3(b): a が上
        assert_eq!(m.record(0, 1).wins, 1);
        assert_eq!(m.rate_vs(0, 1), Some(1000)); // a は b に2勝
    }

    #[test]
    fn 表は作戦と席と二人ずつの比べを出す() {
        let t = Seating::play(&["strong", "weak"], 3, Seating::every_lineup(2, 3), |l| {
            // strong が先の席ほど上、weak はその後(同じ作戦どうしは席の順)
            let mut order: Vec<usize> = (0..l.len()).collect();
            order.sort_by_key(|&i| (l[i], i));
            vec![order.into_iter().map(|i| vec![i]).collect::<Placing>()]
        });
        let text = t.to_string();
        assert!(text.contains("8 卓・3 席(公平なら1位率 33.3%)"), "{text}");
        assert!(text.contains("支配される戦略: weak < strong"), "{text}");
        assert!(t.win_rate(0) > t.win_rate(1));
        assert!(t.seat_rate(0) > t.seat_rate(2));
    }
}
