//! 検出の側: `Fuzz` は各シードを2回流して結果が一致するかを確かめる。

use ledger::rules::{Command, Rules};
use ledger::Ledger;
use omochabox_runtime::testing::Fuzz;

#[test]
fn 帳簿のルールは二度流しても同じ結果になる() {
    Fuzz::<Rules>::new()
        .seeds(1..=100)
        .steps(60)
        .command(|rng, _| Command::Credit {
            name: ["alice", "bob", "carol"][rng.index(3)].to_string(),
            amount: rng.below(300) as u32,
        })
        .check(|before: &Ledger, after: &Ledger, _events: &[_]| {
            // 残高は減らない
            for (name, old) in &before.balances {
                if !matches!(after.balances.get(name), Some(now) if now >= old) {
                    return Err(format!("{name} の残高が減った"));
                }
            }
            Ok(())
        })
        .run();
}

/// 決定論を壊すルール(悪い例)。ルールの外の可変な状態を読んでいる。
/// これは `tests/` に置いている(ルールのファイルに書くと、純粋さの検査も落ちる)。
mod impure {
    use std::sync::atomic::{AtomicU32, Ordering};

    #[derive(Clone, PartialEq, Eq, Debug, Default)]
    pub struct Counter(pub u32);

    /// 呼ばれるたびに変わる、ルールの外の数。
    static OUTSIDE: AtomicU32 = AtomicU32::new(0);

    #[omochabox::rules]
    pub mod rules {
        use super::*;

        #[rule(command)]
        pub fn bump(state: Counter) -> omochabox::Outcome<Counter, u32> {
            let extra = OUTSIDE.fetch_add(1, Ordering::Relaxed);
            omochabox::Outcome::only_event(Counter(state.0 + extra), extra)
        }
    }
}

#[test]
#[should_panic(expected = "determinism is broken")]
fn ルールの外の状態に頼ると二度流しの比較で見つかる() {
    omochabox::Lang::En.set();
    Fuzz::<impure::rules::Rules>::new()
        .seeds(1..=3)
        .command(|_, _| impure::rules::Command::Bump)
        .run();
}
