//! 手書きのテストの進め役(`Driver::script`)が、台本を CLI と同じように流すこと。

use omochabox::Status;
use omochabox_runtime::cli::Entry;
use omochabox_runtime::testing::Driver;
use omochabox_runtime::DebugText;

/// 3 ステップで決着する。決着の後のステップも数える(進めてはいけないことを確かめるため)。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Race {
    ticks: u32,
}

pub type Outcome = omochabox::Outcome<Race, u32>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    #[rule(command)]
    pub fn cheer(state: Race) -> Outcome {
        Outcome::unchanged(state)
    }

    #[rule(on_step, order = 1)]
    pub fn run(state: Race) -> Outcome {
        let ticks = state.ticks + 1;
        Outcome::only_event(Race { ticks }, ticks)
    }

    #[rule(status)]
    pub fn status(state: &Race) -> Status {
        if state.ticks >= 3 {
            Status::finished("goal")
        } else {
            Status::Running
        }
    }
}

use rules::Rules;

#[test]
fn 決着の後の_step_と早送りは_cli_と同じく進めない() {
    let source = "step 10\n@20 cheer\nstep 5\n";
    let mut driver = Driver::<Rules>::new(Race::default());
    assert_eq!(driver.script(source), [1, 2, 3]);
    assert_eq!(driver.steps_taken(), 3);

    let log = Entry::new::<DebugText<Rules>>("race").run(source).unwrap();
    assert!(!log.contains("・4"), "{log}");
}
