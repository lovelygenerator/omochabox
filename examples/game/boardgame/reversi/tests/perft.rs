//! 手順の数を、別の実装が公表している値と比べる(SPEC 12 章)。
//! 公表値はパスを1手と数えるので、`Passed` が出たらその分の1手を使う。

use game_boardgame_reversi::reversi::rules::{Command, Rules};
use game_boardgame_reversi::reversi::{Event, Reversi};
use omochabox::RuleSet;

fn perft(s: &Reversi, depth: u8) -> u64 {
    if depth == 0 || s.end.is_some() {
        return u64::from(depth == 0);
    }
    s.legal_moves()
        .into_iter()
        .map(|at| {
            let out = Rules::handle(s.clone(), Command::Place { at });
            let passed = out.events.iter().any(|e| matches!(e, Event::Passed { .. }));
            // 最後の1手で相手がパスになったときは、パスはその次の手なので数えない
            perft(&out.state, (depth - 1).saturating_sub(u8::from(passed)))
        })
        .sum()
}

#[test]
fn 手順の数が公表値と一致する() {
    let known = [4, 12, 56, 244, 1_396, 8_200, 55_092];
    for (depth, n) in (1..).zip(known) {
        assert_eq!(perft(&Reversi::default(), depth), n, "{depth} 手");
    }
}

/// パスが初めて数に入るのは 9 手目。
#[test]
#[ignore = "重い(--release で)"]
fn 手順の数が公表値と一致する_9手まで() {
    for (depth, n) in [(8, 390_216), (9, 3_005_288)] {
        assert_eq!(perft(&Reversi::default(), depth), n, "{depth} 手");
    }
}
