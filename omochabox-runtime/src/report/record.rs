//! ログのレコード: 台本の実行([`super::exec`])と出力([`super::render`])の間の形。

use omochabox::Status;

use super::render::finished_detail;

/// レコードの時点: 外周のステップ数と、ゲームの時刻(`RuleSet::clock`。なければ None)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct At {
    pub(super) tick: u64,
    pub(super) clock: Option<u64>,
}

impl At {
    /// 整形ログの見出しに出す値(時刻があれば時刻、なければステップ数)。
    pub(super) fn shown(self) -> u64 {
        self.clock.unwrap_or(self.tick)
    }

    /// jsonl の `"tick":N`(時刻があれば `,"clock":M` を足す)。
    pub(super) fn json(self) -> String {
        match self.clock {
            Some(clock) => format!(r#""tick":{},"clock":{clock}"#, self.tick),
            None => format!(r#""tick":{}"#, self.tick),
        }
    }
}

/// ログの1レコード。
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
        /// `Debug` 表記(jsonl の `value`)。ほかの形式では作らない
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
        /// 決着の状態(結果のラベル・数値・順位)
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

    /// 折りたたみで比べる中身(ステップ数・行番号・何回目かは比べない)。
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

/// 台本の1行(展開後)が出したレコードの範囲。
pub(super) struct Block {
    pub(super) line: usize,
    pub(super) iteration: Option<(u64, u64)>,
    pub(super) range: std::ops::Range<usize>,
}
