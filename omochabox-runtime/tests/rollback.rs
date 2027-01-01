//! 巻き戻しつきの進め役 `sync::Rollback`。遅れて届いたコマンドをやり直して取り込むと、
//! 最初から全部のコマンドで進めた結果と一致することを確かめる。

use omochabox_runtime::sync::{PlayerCommand, PlayerId, RejectReason, Rollback};
use omochabox_runtime::{Runtime, ValueRuntime};

/// 並びの影響が出るように、値を「10 倍して足す」。毎ステップ `ticks` が 1 増える。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Counter {
    value: u64,
    ticks: u64,
}

pub type Outcome = omochabox::Outcome<Counter, u64>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn push(state: Counter, digit: u64) -> Outcome {
        let value = state.value * 10 % 1_000_000_007 + digit;
        Outcome::only_event(Counter { value, ..state }, value)
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Counter) -> Outcome {
        Outcome::unchanged(Counter {
            ticks: state.ticks + 1,
            ..state
        })
    }
}

use rules::{Command, Rules};

fn cmd(tick: u64, player: u32, seq: u32, digit: u64) -> PlayerCommand<Command> {
    PlayerCommand::new(tick, PlayerId(player), seq, Command::Push { digit })
}

#[test]
fn 遅れて届いたコマンドでやり直すと最初から進めた結果と一致する() {
    // (ティック, プレイヤー, 送信順, 数字, 届くティック)
    let all = [
        (0, 0, 0, 1, 0),
        (1, 1, 0, 2, 4),
        (1, 0, 0, 3, 1),
        (2, 1, 0, 4, 2),
        (2, 1, 1, 5, 5),
        (3, 0, 0, 6, 6),
        (5, 1, 0, 7, 5),
    ];
    let mut rb = Rollback::<Rules>::new(Counter::default(), 4);
    for now in 0..8 {
        for (t, p, s, d, _) in all.iter().filter(|x| x.4 == now) {
            rb.submit(cmd(*t, *p, *s, *d)).unwrap();
        }
        rb.advance();
    }
    // 正解: 並び順規則 (プレイヤー, 送信順) で最初から
    let mut rt = ValueRuntime::<Rules>::from_state(Counter::default());
    for t in 0..8 {
        let mut now: Vec<_> = all.iter().filter(|x| x.0 == t).collect();
        now.sort_by_key(|x| (x.1, x.2));
        for (_, _, _, d, _) in now {
            rt.command(Command::Push { digit: *d });
        }
        rt.step();
    }
    assert_eq!(rb.tick(), 8);
    assert_eq!(rb.state(), rt.state());
    assert!(rb.resimulated() > 0);
}

#[test]
fn 窓より古いコマンドと重複は受け付けない() {
    let mut rb = Rollback::<Rules>::new(Counter::default(), 2);
    for _ in 0..5 {
        rb.advance();
    }
    assert_eq!(rb.oldest(), 3);
    assert_eq!(
        rb.submit(cmd(2, 0, 0, 1)),
        Err(RejectReason::TooLate { tick: 2, now: 5 })
    );
    rb.submit(cmd(3, 0, 0, 1)).unwrap();
    assert_eq!(rb.submit(cmd(3, 0, 0, 9)), Err(RejectReason::Duplicate));
}

#[test]
fn やり直した最初のティックと写しが分かる() {
    let mut rb = Rollback::<Rules>::new(Counter::default(), 4);
    rb.advance();
    rb.advance();
    assert_eq!(rb.last_rollback(), None);
    rb.submit(cmd(0, 0, 0, 7)).unwrap();
    let events = rb.advance();
    assert!(events.is_empty(), "やり直した区間のイベントは返さない");
    assert_eq!(rb.last_rollback(), Some(0));
    assert_eq!(rb.resimulated(), 2);
    assert_eq!(rb.state().value, 7);
    // ティック 1 の始まりの写しは、やり直した後の値
    assert_eq!(rb.snapshot_at(1).unwrap().state.value, 7);
    assert_eq!(rb.snapshot_at(0).unwrap().state.value, 0);
    assert!(rb.snapshot_at(9).is_none());
}

#[test]
fn 途中の写しから始められる() {
    let mut first = Rollback::<Rules>::new(Counter::default(), 3);
    first.submit(cmd(0, 0, 0, 4)).unwrap();
    first.advance();
    first.advance();
    let mut joined = Rollback::<Rules>::from_snapshot(first.snapshot(), 3);
    assert_eq!(joined.tick(), 2);
    assert_eq!(
        joined.submit(cmd(1, 0, 0, 1)),
        Err(RejectReason::TooLate { tick: 1, now: 2 })
    );
    joined.submit(cmd(2, 0, 0, 5)).unwrap();
    first.submit(cmd(2, 0, 0, 5)).unwrap();
    joined.advance();
    first.advance();
    assert_eq!(joined.state(), first.state());
}
