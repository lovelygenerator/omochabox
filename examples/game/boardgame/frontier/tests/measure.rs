//! 遊び手 `Builder` の計測。既定では走らない。
//!
//! cargo test --release -p game-boardgame-frontier --test measure -- --ignored --nocapture

mod common;

use common::{start, start_on, Builders, Lineup, Style};
use game_boardgame_frontier::frontier::board::geometry;
use game_boardgame_frontier::frontier::rules::Rules;
use game_boardgame_frontier::frontier::Config;
use game_boardgame_frontier::frontier::{
    choices, view, waiting_for, Event, Game, Layout, Resource, Role, Seat, Title,
};
use omochabox::RuleSet;
use omochabox_runtime::testing::Policy;
use omochabox_runtime::testing::{parallel, Choices, Fuzz, Reach, Seating, Tally};

#[test]
#[ignore]
fn 全員が_builder_の卓() {
    for players in 2..=4u8 {
        let runs = Fuzz::<Rules>::from_start(start(players))
            .seeds(1..=200)
            .steps(20_000)
            .no_steps()
            .policy(Builders)
            // 展開の推移: 席ごとの得点(差が 1 点以下を接戦と数える)
            .trace(|g: &Game| {
                (0..g.seats.len())
                    .map(|i| i64::from(g.vp(Seat::from_index(i))))
                    .collect()
            })
            .stop_on_finished()
            .determinism(false)
            .round_trip(false)
            .run();
        let mut tally = Tally::of(&runs);
        tally.swings(&runs, 1);
        println!("{players}人: {tally}");
    }
}

/// 選択の幅: コマンドの使われ方・無効操作の割合・手番の席の選べる操作の数(R-097 の `choices`)。
/// `choices` は捨て札・申し出・計画の一部を列挙しないので、それらを選んだ局面は 0 手と数える。
#[test]
#[ignore]
fn 選択の幅() {
    for players in [2u8, 4] {
        let runs = Fuzz::<Rules>::from_start(start(players))
            .seeds(1..=200)
            .steps(20_000)
            .no_steps()
            .policy(Builders)
            .options(|g: &Game| {
                waiting_for(g)
                    .first()
                    .map_or(0, |&me| choices(&view(g, Some(Role::Seat(me))), me).len())
            })
            .ignored(|ev: &[Event]| ev.iter().any(|e| matches!(e, Event::Ignored { .. })))
            .stop_on_finished()
            .determinism(false)
            .round_trip(false)
            .run();
        println!("{players}人: {}", Choices::of(&runs));
    }
}

/// 状態の到達数: 建物と街道の配置(盤の上の形)が何通り現れたか。資源・手札・山札の差は数えない。
/// 実行を足しても新しい配置が出続けるか(頭打ちにならないか)を見る。
/// 盤の種類別に出す。無作為の盤は実行ごとに盤が違い重ならないので、頭打ちの目安になるのは固定の盤(遊び手の届く範囲)。
#[test]
#[ignore]
fn 状態の到達数() {
    for players in [2u8, 4] {
        for layout in [Layout::Fixed, Layout::Random] {
            let runs = Fuzz::<Rules>::from_start(start_on(players, Some(layout)))
                .seeds(1..=200)
                .steps(20_000)
                .no_steps()
                .policy(Builders)
                .reach(|g: &Game| format!("{:?}{:?}", g.vertices, g.edges))
                .stop_on_finished()
                .determinism(false)
                .round_trip(false)
                .run();
            println!("{players}人・{layout}の盤: {}", Reach::of(&runs));
        }
    }
}

/// 作戦の総当たり(3人・4人): 席ごとに builder / random を割り当てたすべての並びで流し、
/// 作戦ごとの1位率・平均順位、席順の偏り、2人ずつの比べを出す。
/// 盤の種類別に出す。固定の盤では `Builder` の初期配置が毎回同じになり、席の偏りは盤の場所の差を表す
/// (12-10。3人の固定の盤で p3 が水の多い場所を取り、builder 同士の1位率が 86%。無作為の盤ではほぼ公平)。
#[test]
#[ignore]
fn 作戦の総当たり() {
    let names = Style::ALL.map(Style::name);
    let roles = ["p1", "p2", "p3", "p4"];
    for players in [3u8, 4] {
        for layout in [Layout::Fixed, Layout::Random] {
            let seats = &roles[..usize::from(players)];
            let lineups = Seating::every_lineup(names.len(), seats.len());
            let table = Seating::play(&names, seats.len(), lineups, |lineup| {
                Fuzz::<Rules>::from_start(start_on(players, Some(layout)))
                    .seeds(1..=50)
                    .steps(20_000)
                    .no_steps()
                    .policy(Lineup::new(lineup))
                    .stop_on_finished()
                    .determinism(false)
                    .round_trip(false)
                    .run()
                    .iter()
                    .map(|r| Seating::placing(r, seats))
                    .collect::<Vec<_>>()
            });
            println!("{players}人・{layout}の盤: {table}\n");
        }
    }
}

/// 席の偏り: 全員が builder の卓を盤の種類別に流し、席ごとの1位率を出す(作戦の差を除いた席だけの差)。
#[test]
#[ignore]
fn 席の偏り() {
    let roles = ["p1", "p2", "p3", "p4"];
    for players in [3u8, 4] {
        let seats = &roles[..usize::from(players)];
        for layout in [Layout::Fixed, Layout::Random] {
            let table = Seating::play(&["builder"], seats.len(), [vec![0; seats.len()]], |_| {
                // シードを分けて使えるコアの数で流す(結果は1つのスレッドで流したのと同じ)
                parallel(1..=500, 0, |seeds| {
                    Fuzz::<Rules>::from_start(start_on(players, Some(layout)))
                        .seeds(seeds)
                        .steps(20_000)
                        .no_steps()
                        .policy(Builders)
                        .stop_on_finished()
                        .determinism(false)
                        .round_trip(false)
                        .run()
                })
                .iter()
                .map(|r| Seating::placing(r, seats))
                .collect::<Vec<_>>()
            });
            let rates: Vec<String> = (0..seats.len())
                .map(|i| {
                    let r = table.seat_rate(i).unwrap_or(0);
                    format!("{} {}.{}%", seats[i], r / 10, r % 10)
                })
                .collect();
            println!("{players}人・{layout}の盤: {}", rates.join(" "));
        }
    }
}

/// 計画カードの効き目: 1席だけ計画カードを優先する遊び手(`planner`。衛兵は使えるたびに使い、
/// 建てられなければ買う)にし、残りを builder にした卓で、作戦ごとの1位率と、計画カード・衛兵・守備隊の出方を数える。
/// 全員が builder の卓では計画カードを買うことがほとんどない(0.1% 未満)ため、カードが展開に効くかはこの卓で見る。
#[test]
#[ignore]
fn 計画カードの効き目() {
    let styles = [Style::Builder, Style::Planner];
    let names = styles.map(Style::name);
    let roles = ["p1", "p2", "p3", "p4"];
    for players in [3u8, 4] {
        for layout in [Layout::Fixed, Layout::Random] {
            let seats = &roles[..usize::from(players)];
            let lineups = Seating::against(names.len(), seats.len(), 0);
            let mut cards = Tally::new();
            let table = Seating::play(&names, seats.len(), lineups, |lineup| {
                let runs = Fuzz::<Rules>::from_start(start_on(players, Some(layout)))
                    .seeds(1..=100)
                    .steps(20_000)
                    .no_steps()
                    .policy(Lineup::of(&styles, lineup))
                    .stop_on_finished()
                    .determinism(false)
                    .round_trip(false)
                    .run();
                for run in &runs {
                    let style = |s: &Seat| styles[lineup[s.index()]].name();
                    for e in &run.events {
                        let key = match e {
                            Event::Bought { seat, .. } => format!("{} 買った", style(seat)),
                            Event::GuardPlayed { seat, .. } => format!("{} 衛兵", style(seat)),
                            Event::PlentyPlayed { seat, .. }
                            | Event::PavingPlayed { seat }
                            | Event::Hoarded { seat, .. } => format!("{} ほかの計画", style(seat)),
                            Event::TitleChanged {
                                title: Title::Garrison,
                                to: Some(seat),
                                ..
                            } => format!("{} 守備隊を取った", style(seat)),
                            Event::Won { seat, .. } => {
                                let g = &run.state;
                                if g.monuments(*seat) > 0 {
                                    format!("{} 記念碑ありで勝った", style(seat))
                                } else {
                                    continue;
                                }
                            }
                            _ => continue,
                        };
                        cards.count(key);
                    }
                }
                runs.iter()
                    .map(|r| Seating::placing(r, seats))
                    .collect::<Vec<_>>()
            });
            println!("{players}人・{layout}の盤: {table}");
            println!("  計画カードの出方(全卓の合計): {:?}\n", cards.counts());
        }
    }
}

/// 目の出やすさ(2 と 12 は 1、6 と 8 は 5)。
fn pips(number: u8) -> u32 {
    match number {
        2..=6 => u32::from(number) - 1,
        8..=12 => 13 - u32::from(number),
        _ => 0,
    }
}

/// 席の初期の生産量: 初期配置を終えた時点で、その席の建物に接する資源のタイルの出やすさの和(36 回振ったときの期待枚数)。
/// 資源の種類ごと(`Resource::index` の順)。
fn production(g: &Game, seat: Seat) -> [u32; 5] {
    let geo = geometry();
    let mut out = [0; 5];
    for (x, b) in g.vertices.iter().enumerate() {
        if !b.is_some_and(|b| b.owner == seat) {
            continue;
        }
        for &h in &geo.vertex_hexes[x] {
            if let Some(r) = g.board.terrain[h].resource() {
                out[r.index()] += pips(g.board.number[h]);
            }
        }
    }
    out
}

/// 席の偏りを盤の場所で説明する: 全員が builder の卓で、初期配置を終えた時点の席ごとの生産量(上の `production`)と、
/// 生産量の順位ごとの1位率を出す。固定の盤で席の偏りが大きいのが、生産量の差で説明できるかを見る。
/// 生産量は全資源の和と、宿場町の資源(水・銅。宿場町は水 3・銅 2)の和の2通りで比べる。
#[test]
#[ignore]
fn 席の偏りと初期の生産量() {
    for players in [3u8, 4] {
        for layout in [Layout::Fixed, Layout::Random] {
            let n = usize::from(players);
            let games = 500u64;
            let mut prod_sum = vec![0u64; n];
            let mut town_sum = vec![0u64; n];
            let mut wins_by_rank = vec![0u64; n];
            let mut wins_by_town_rank = vec![0u64; n];
            let mut finished = 0u64;
            for seed in 1..=games {
                let mut g = Game::new(Config {
                    players,
                    seed,
                    layout,
                    target: 10,
                    max_turns: 200,
                });
                let mut policy = Builders;
                let mut rng = omochabox_runtime::testing::Rng::new(seed);
                let mut prod: Option<Vec<[u32; 5]>> = None;
                let mut winner = None;
                for _ in 0..20_000 {
                    if prod.is_none() && g.turn > 0 {
                        prod = Some(
                            (0..n)
                                .map(|i| production(&g, Seat::from_index(i)))
                                .collect(),
                        );
                    }
                    let Some(c) = policy.choose(&mut rng, &g) else {
                        break;
                    };
                    let out = Rules::handle(g, c);
                    g = out.state;
                    if let Some(Event::Won { seat, .. }) =
                        out.events.iter().find(|e| matches!(e, Event::Won { .. }))
                    {
                        winner = Some(*seat);
                        break;
                    }
                }
                let (Some(prod), Some(winner)) = (prod, winner) else {
                    continue;
                };
                finished += 1;
                let all: Vec<u32> = prod.iter().map(|p| p.iter().sum()).collect();
                let town: Vec<u32> = prod
                    .iter()
                    .map(|p| p[Resource::Water.index()] + p[Resource::Copper.index()])
                    .collect();
                for i in 0..n {
                    prod_sum[i] += u64::from(all[i]);
                    town_sum[i] += u64::from(town[i]);
                }
                // 勝った席の生産量の順位(同じ量は上の順位にまとめる。0 が最多)
                let rank = |v: &[u32]| v.iter().filter(|&&p| p > v[winner.index()]).count();
                wins_by_rank[rank(&all)] += 1;
                wins_by_town_rank[rank(&town)] += 1;
            }
            let avg = |sum: &[u64]| -> String {
                (0..n)
                    .map(|i| format!("p{} {:.1}", i + 1, sum[i] as f64 / finished as f64))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let by_rank = |wins: &[u64]| -> String {
                wins.iter()
                    .enumerate()
                    .map(|(r, w)| {
                        format!("{}位 {:.1}%", r + 1, *w as f64 * 100.0 / finished as f64)
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            println!("{players}人・{layout}の盤(決着 {finished}/{games})");
            println!(
                "  全資源: 平均 {} / 勝った席の順位 {}",
                avg(&prod_sum),
                by_rank(&wins_by_rank)
            );
            println!(
                "  水と銅: 平均 {} / 勝った席の順位 {}",
                avg(&town_sum),
                by_rank(&wins_by_town_rank)
            );
        }
    }
}
