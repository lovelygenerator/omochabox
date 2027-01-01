//! 診断値(`Traced`)を `Fuzz` と `Driver` が受け取る。診断値はイベントにも状態にも載らない。

use omochabox_runtime::testing::{Driver, Fuzz};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Board {
    score: u32,
}

/// 1コマンドで処理した段の数
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Diag {
    waves: u8,
}

pub type Outcome = omochabox::Outcome<Board, String>;
pub type Traced = omochabox::Traced<Board, String, Diag>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 段を `waves` 回処理する。段の数は診断値で返す
    #[rule(command)]
    pub fn chain(state: Board, waves: u8) -> Traced {
        let score = state.score + u32::from(waves);
        Traced::new(
            Outcome::only_event(Board { score }, format!("scored {score}")),
            Diag { waves },
        )
    }

    #[rule(command)]
    pub fn reset(_state: Board) -> Outcome {
        Outcome::unchanged(Board::default())
    }

    #[rule(on_step, order = 1)]
    pub fn tick(state: Board) -> Outcome {
        Outcome::unchanged(state)
    }
}

use rules::{Command, Rules};

fn random(rng: &mut omochabox_runtime::testing::Rng, _: &Board) -> Command {
    if rng.chance(1, 4) {
        Command::Reset
    } else {
        Command::Chain {
            waves: rng.below(10) as u8,
        }
    }
}

#[test]
fn fuzzは各コマンドの診断値をコマンドと同じ順で残す() {
    let runs = Fuzz::<Rules>::new()
        .seeds(1..=3)
        .steps(20)
        .command(random)
        .run();
    for r in &runs {
        assert_eq!(r.diags.len(), r.commands.len());
        for ((_, c), d) in r.commands.iter().zip(&r.diags) {
            match c {
                Command::Chain { waves } => assert_eq!(d.waves, *waves),
                Command::Reset => assert_eq!(*d, Diag::default()),
            }
        }
    }
}

#[test]
fn 診断値の不変条件が崩れたら最小の再現手順つきで落ちる() {
    let result = std::panic::catch_unwind(|| {
        Fuzz::<Rules>::new()
            .seeds(1..=3)
            .steps(30)
            .command(random)
            .check_diag(|d: &Diag| {
                if d.waves < 9 {
                    Ok(())
                } else {
                    Err(format!("段が {}", d.waves))
                }
            })
            .run();
    });
    let message = *result
        .expect_err("段が 9 のコマンドで落ちる")
        .downcast::<String>()
        .expect("文字列のメッセージ");
    assert!(message.contains("段が 9"), "{message}");
    assert!(message.contains("chain 9"), "{message}");
}

#[test]
fn driverは最後のコマンドの診断値を見せる() {
    let mut d = Driver::<Rules>::new(Board::default());
    assert_eq!(d.last_diag(), None);
    d.command(Command::Chain { waves: 4 });
    assert_eq!(d.last_diag(), Some(&Diag { waves: 4 }));
    d.command(Command::Reset);
    assert_eq!(d.last_diag(), Some(&Diag::default()));
    assert_eq!(d.state(), &Board::default());
}
