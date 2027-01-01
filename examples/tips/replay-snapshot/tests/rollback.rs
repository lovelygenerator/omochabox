//! 巻き戻し(`sync::Rollback`): 待たずに進め、遅れて届いたコマンドを写しからやり直して取り込む。

use omochabox_runtime::sync::{PlayerCommand, PlayerId, Rollback};
use omochabox_runtime::{Runtime, ValueRuntime};
use tally::rules::{Command, Rules};
use tally::Tally;

const ME: PlayerId = PlayerId(0);
const FRIEND: PlayerId = PlayerId(1);

#[test]
fn 遅れて届いたコマンドを取り込むと最初から全部で進めた結果と一致する() {
    // 4 ティック前までさかのぼれる
    let mut rb = Rollback::<Rules>::new(Tally::default(), 4);
    for now in 0..10 {
        if now == 2 {
            rb.submit(PlayerCommand::new(
                now,
                ME,
                0,
                Command::SetBonus { bonus: 3 },
            ))
            .unwrap();
        }
        if now == 6 {
            // 相手がティック 3 に出した点が、今ごろ届いた
            rb.submit(PlayerCommand::new(
                3,
                FRIEND,
                0,
                Command::Add { amount: 50 },
            ))
            .unwrap();
        }
        rb.advance();
        if now == 6 {
            assert_eq!(rb.last_rollback(), Some(3), "ティック 3 からやり直した");
        }
    }

    let mut all = ValueRuntime::<Rules>::default();
    for now in 0..10 {
        if now == 2 {
            all.command(Command::SetBonus { bonus: 3 });
        }
        if now == 3 {
            all.command(Command::Add { amount: 50 });
        }
        all.step();
    }
    assert_eq!(rb.state(), all.state());
}
