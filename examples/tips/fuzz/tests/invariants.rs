//! Fuzz の使い方: 不変条件 `check` と、操作を作る関数 `command` を書くだけ。

use bank::{buggy_rules, rules, Bank, Event, FEE};
use omochabox_runtime::testing::{Fuzz, Rng};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// 不変条件(= 仕様): お金は増えも消えもしない。崩れたら理由を返す。
fn check(_before: &Bank, after: &Bank, _events: &[Event]) -> Result<(), String> {
    let total = after.a + after.b + after.fees + after.withdrawn;
    if total != after.deposited {
        return Err(format!(
            "お金が合わない: A{} + B{} + 手数料{} + 引き出し{} = {total} ≠ 預けた{}",
            after.a, after.b, after.fees, after.withdrawn, after.deposited
        ));
    }
    Ok(())
}

fn amount(rng: &mut Rng) -> u32 {
    rng.below(20) as u32
}

#[test]
fn ランダムな操作列でもお金は増えも消えもしない() {
    Fuzz::<rules::Rules>::new()
        .seeds(1..=200)
        .steps(60)
        .command(|rng, _| match rng.below(3) {
            0 => rules::Command::Deposit {
                amount: amount(rng),
            },
            1 => rules::Command::Transfer {
                amount: amount(rng),
            },
            _ => rules::Command::Withdraw {
                amount: amount(rng),
            },
        })
        .check(check)
        .run();
}

/// 失敗したときの panic メッセージ(シード・手数・操作・直前の状態・履歴が入っている)を取り出す。
fn failure_message(f: impl FnOnce()) -> String {
    let err = catch_unwind(AssertUnwindSafe(f)).expect_err("失敗するはず");
    err.downcast_ref::<String>()
        .cloned()
        .or_else(|| err.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

#[test]
fn 手数料の足し忘れのバグを見つけてシードと操作を報告する() {
    let message = failure_message(|| {
        Fuzz::<buggy_rules::Rules>::new()
            .seeds(1..=50)
            .steps(30)
            .command(|rng, _| {
                if rng.chance(1, 2) {
                    buggy_rules::Command::Deposit {
                        amount: amount(rng),
                    }
                } else {
                    buggy_rules::Command::Transfer {
                        amount: amount(rng),
                    }
                }
            })
            .check(check)
            .run();
    });
    assert!(message.contains("seed="), "{message}");
    assert!(message.contains("お金が合わない"), "{message}");
}

#[test]
fn 一度も生成されないコマンドは失敗する() {
    // `withdraw` を生成する関数に足し忘れると、Fuzz が気づく
    let message = failure_message(|| {
        Fuzz::<rules::Rules>::new()
            .seeds(1..=5)
            .steps(30)
            .command(|rng, _| {
                if rng.chance(1, 2) {
                    rules::Command::Deposit {
                        amount: amount(rng),
                    }
                } else {
                    rules::Command::Transfer {
                        amount: amount(rng),
                    }
                }
            })
            .check(check)
            .run();
    });
    assert!(message.contains("withdraw"), "{message}");
}

#[test]
fn 手数料の定数は送金のたびに集計される() {
    use omochabox_runtime::{Runtime, ValueRuntime};
    let mut rt = ValueRuntime::<rules::Rules>::default();
    rt.command(rules::Command::Deposit { amount: 100 });
    rt.command(rules::Command::Transfer { amount: 10 });
    assert_eq!(rt.state().fees, FEE);
    assert_eq!(rt.state().a, 100 - 10 - FEE);
}
