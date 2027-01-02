//! `Fuzz` のルールごとの検査: 不変条件を崩したルールの次のルールへは進まない。

use std::panic::{catch_unwind, AssertUnwindSafe};

use omochabox_runtime::testing::Fuzz;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Tank {
    level: u32,
}

pub type Outcome = omochabox::Outcome<Tank, ()>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn fill(state: Tank) -> Outcome {
        Outcome::unchanged(Tank {
            level: state.level.max(9),
        })
    }

    /// 上限 10 を超えさせる(不変条件を崩す)
    #[rule(on_step, order = 1)]
    pub fn leak_in(state: Tank) -> Outcome {
        Outcome::unchanged(Tank {
            level: state.level + 1,
        })
    }

    /// 上限を超えた状態は受け付けない
    #[rule(on_step, order = 2)]
    pub fn gauge(state: Tank) -> Outcome {
        assert!(state.level <= 10, "目盛りの外");
        Outcome::unchanged(state)
    }
}

use rules::{Command, Rules};

#[test]
fn 不変条件を崩したルールの名前と再現手順が出る() {
    omochabox::Lang::En.set();
    let result = catch_unwind(AssertUnwindSafe(|| {
        Fuzz::<Rules>::new()
            .command(|_, _| Command::Fill)
            .check(|_, after, _| {
                if after.level <= 10 {
                    Ok(())
                } else {
                    Err(format!("水位が {}", after.level))
                }
            })
            .run();
    }));
    let panic = result.unwrap_err();
    let message = panic.downcast_ref::<String>().expect("Fuzz のメッセージ");
    assert!(
        message.contains("the invariant is broken: 水位が 11"),
        "{message}"
    );
    assert!(message.contains("operation=leak_in"), "{message}");
    assert!(message.contains("  fill\n  step 2\n"), "{message}");
}
