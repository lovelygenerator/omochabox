//! Log records: the form between running a script ([`super::exec`]) and printing it ([`super::render`]).

use omochabox::Status;

use super::render::finished_detail;

/// The moment of a record: the outer step count and the in-game time (`RuleSet::clock`, or None).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct At {
    pub(super) tick: u64,
    pub(super) clock: Option<u64>,
}

impl At {
    /// The value in the heading of a text log (the clock if there is one, otherwise the step count).
    pub(super) fn shown(self) -> u64 {
        self.clock.unwrap_or(self.tick)
    }

    /// `"tick":N` in jsonl (with `,"clock":M` if there is a clock).
    pub(super) fn json(self) -> String {
        match self.clock {
            Some(clock) => format!(r#""tick":{},"clock":{clock}"#, self.tick),
            None => format!(r#""tick":{}"#, self.tick),
        }
    }
}

/// One record of a log.
pub(super) enum Record {
    Command {
        line: usize,
        at: At,
        text: String,
        iteration: Option<(u64, u64)>,
    },
    Step {
        at: At,
    },
    Event {
        line: usize,
        at: At,
        text: String,
        /// The `Debug` output (`value` in jsonl). Not made for other formats
        debug: Option<String>,
    },
    State {
        line: usize,
        at: At,
        text: String,
    },
    Finished {
        line: usize,
        at: At,
        /// The final status (the result label, attributes and ranking)
        status: Status,
    },
}

impl Record {
    pub(super) fn tick(&self) -> Option<u64> {
        match self {
            Record::Command { at, .. }
            | Record::Step { at }
            | Record::Event { at, .. }
            | Record::State { at, .. }
            | Record::Finished { at, .. } => Some(at.shown()),
        }
    }

    /// What folding compares (not the step count, the line number or the iteration).
    pub(super) fn signature(&self) -> String {
        match self {
            Record::Command { text, .. } => format!(">{text}"),
            Record::Step { .. } => "step".to_string(),
            Record::Event { text, .. } => format!("・{text}"),
            Record::State { text, .. } => format!("→{text}"),
            Record::Finished { status, .. } => {
                format!(
                    "■{}{}",
                    status.result().unwrap_or(""),
                    finished_detail(status)
                )
            }
        }
    }
}

/// The range of records produced by one line of the (expanded) script.
pub(super) struct Block {
    pub(super) line: usize,
    pub(super) iteration: Option<(u64, u64)>,
    pub(super) range: std::ops::Range<usize>,
}
