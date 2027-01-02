//! Turns log records into text logs (text / brief) and jsonl.

use omochabox::__tr as tr;
use std::fmt::Write as _;

use omochabox::{AttrValue, Status};

use super::narrate::Narrate;
use super::record::{Block, Record};

/// A formatted log for people. Where `repeat` produces the same output from the same line several times in a row, only
/// the first is printed and the rest (two or more) are folded into one line, "… same line, K times".
/// Where only the numbers change, by a constant amount each time (`e1`, `e2` and so on), the first and the last are
/// printed and the ones between (two or more) are folded into "… line with steadily changing numbers, K times".
/// A `repeat … end` block folds the same way, one round of its lines at a time.
/// Either way, the folded lines can be restored from the first (and last) ones. jsonl is never folded.
pub(super) fn text<N: Narrate>(records: &[Record], blocks: &[Block]) -> String {
    let log = Rounds { records, blocks };
    let mut out = String::new();
    let mut i = 0;
    while i < blocks.len() {
        let first = &blocks[i];
        let Some((a, total)) = first.iteration else {
            write_records::<N>(&mut out, &records[first.range.clone()]);
            i += 1;
            continue;
        };
        // 1回分の組の長さ: 同じ回(a/total)の行が続く数。1行の repeat は 1
        let p = blocks[i..]
            .iter()
            .take_while(|b| b.iteration == Some((a, total)))
            .count();
        log.write::<N>(&mut out, i, p);
        let start = i;
        i += p;
        if log.signature(start, p).is_empty() {
            continue;
        }
        let (rounds, same) = log.repeated(start, p, a, total);
        let fold = Fold {
            from: i,
            p,
            first: a,
            total,
            lines: log.lines_of(start, p),
        };
        if same && rounds >= 2 {
            fold.write_note::<N>(&mut out, &log, true, rounds);
            i += rounds * p;
        } else if !same && rounds >= 3 {
            // 最後の回は出して、どこまで変わったかを読めるようにする
            let hidden = rounds - 1;
            fold.write_note::<N>(&mut out, &log, false, hidden);
            log.write::<N>(&mut out, i + hidden * p, p);
            i += rounds * p;
        }
    }
    out
}

/// Groups of lines (`Block`) of a text log, and the records in them.
struct Rounds<'r> {
    records: &'r [Record],
    blocks: &'r [Block],
}

impl Rounds<'_> {
    /// The contents of a group (blocks[from..from + p])
    fn signature(&self, from: usize, p: usize) -> Vec<String> {
        self.blocks[from..from + p]
            .iter()
            .flat_map(|b| self.records[b.range.clone()].iter().map(Record::signature))
            .collect()
    }

    /// The line numbers of a group
    fn lines_of(&self, from: usize, p: usize) -> Vec<usize> {
        self.blocks[from..from + p].iter().map(|b| b.line).collect()
    }

    /// Writes a group to the text log
    fn write<N: Narrate>(&self, out: &mut String, from: usize, p: usize) {
        for b in &self.blocks[from..from + p] {
            write_records::<N>(out, &self.records[b.range.clone()]);
        }
    }

    /// The first step count of a group
    fn tick_of(&self, from: usize, p: usize) -> Option<u64> {
        self.blocks[from..from + p]
            .iter()
            .flat_map(|b| self.records[b.range.clone()].iter())
            .find_map(Record::tick)
    }

    /// After the group at `start` (the a-th iteration), how many following groups of the same lines can be folded, and
    /// whether their contents are all the same. Groups where only the numbers change by a constant amount can also be
    /// folded (the second iteration decides the amount).
    fn repeated(&self, start: usize, p: usize, a: u64, total: u64) -> (usize, bool) {
        let lines = self.lines_of(start, p);
        let (mask, base) = split_numbers(&self.signature(start, p));
        let first_next = start + p;
        // 回ごとの数の増え方。全部 0 なら同じ中身の繰り返し
        let mut delta: Option<Vec<i128>> = None;
        let mut rounds = 0usize; // 1回目の後に続いて畳める回の数
        loop {
            let from = first_next + rounds * p;
            let k = rounds as u64 + 1;
            if from + p > self.blocks.len()
                || self.blocks[from..from + p]
                    .iter()
                    .any(|b| b.iteration != Some((a + k, total)))
                || self.lines_of(from, p) != lines
            {
                break;
            }
            let (m, nums) = split_numbers(&self.signature(from, p));
            if m != mask || nums.len() != base.len() {
                break;
            }
            let k = k as i128;
            // 数は 0 以上の i128 なので、差はあふれない
            let d =
                delta.get_or_insert_with(|| nums.iter().zip(&base).map(|(n, b)| n - b).collect());
            let fits = nums
                .iter()
                .zip(&base)
                .zip(d.iter())
                .all(|((n, b), d)| d.checked_mul(k).and_then(|x| b.checked_add(x)) == Some(*n));
            if !fits {
                break;
            }
            rounds += 1;
        }
        let same = delta.as_ref().map_or(true, |d| d.iter().all(|d| *d == 0));
        (rounds, same)
    }
}

/// A range to fold (from `from`, the group after the first one).
struct Fold {
    from: usize,
    /// The number of lines in one group
    p: usize,
    /// Which iteration the first one is
    first: u64,
    total: u64,
    /// The line numbers of a group
    lines: Vec<usize>,
}

impl Fold {
    /// Writes one line: "… same line, K times (line L, a-b of total, t t1-t2)". `same` is false if the numbers change.
    fn write_note<N: Narrate>(&self, out: &mut String, log: &Rounds<'_>, same: bool, count: usize) {
        let (p, lines) = (self.p, &self.lines);
        // 行の表記: 1行なら「line L」、組なら「lines L1-L2」
        let place = if p == 1 {
            tr!("line {}", "行{}", lines[0])
        } else {
            tr!("lines {}-{}", "行{}〜{}", lines[0], lines[p - 1])
        };
        let what = match (same, p) {
            (true, 1) => tr!("same line", "同じ行"),
            (true, _) => tr!("same {p} lines", "同じ{p}行の組"),
            (false, 1) => tr!(
                "line with steadily changing numbers",
                "数だけが一定の幅で変わる行"
            ),
            (false, _) => tr!(
                "{p} lines with steadily changing numbers",
                "数だけが一定の幅で変わる{p}行の組"
            ),
        };
        let last = self.from + (count - 1) * p;
        let ticks = match (log.tick_of(self.from, p), log.tick_of(last, p)) {
            (Some(t1), Some(t2)) if t1 != t2 => tr!(", {} {t1}-{t2}", "、{} {t1}〜{t2}", N::STEP),
            _ => String::new(),
        };
        let _ = writeln!(
            out,
            "         … {}",
            tr!(
                "{what}, {count} times ({place}, {}-{} of {}{ticks})",
                "{what}が {count} 回({place} {}〜{}/{}{ticks})",
                self.first + 1,
                self.first + count as u64,
                self.total,
            )
        );
    }
}

/// Splits lines of text into their shape, with runs of digits (decimal numbers) replaced by `#`, and the list of
/// those numbers. Numbers too large to read stay as text.
fn split_numbers(lines: &[String]) -> (Vec<String>, Vec<i128>) {
    let mut numbers = Vec::new();
    let masks = lines
        .iter()
        .map(|line| {
            let mut mask = String::new();
            let mut digits = String::new();
            let mut flush = |digits: &mut String, mask: &mut String| {
                if digits.is_empty() {
                    return;
                }
                match digits.parse::<i128>() {
                    Ok(n) => {
                        numbers.push(n);
                        mask.push('#');
                    }
                    Err(_) => mask.push_str(digits),
                }
                digits.clear();
            };
            for c in line.chars() {
                if c.is_ascii_digit() {
                    digits.push(c);
                } else {
                    flush(&mut digits, &mut mask);
                    mask.push(c);
                }
            }
            flush(&mut digits, &mut mask);
            mask
        })
        .collect();
    (masks, numbers)
}

fn write_records<N: Narrate>(out: &mut String, records: &[Record]) {
    for r in records {
        let _ = match r {
            Record::Command {
                line,
                at,
                text,
                iteration,
            } => {
                let place = match iteration {
                    Some((i, n)) => tr!("line {line}, {i}/{n}", "行{line} {i}/{n}"),
                    None => tr!("line {line}", "行{line}"),
                };
                writeln!(out, "[{}{:>4}] > {text}  ({place})", N::STEP, at.shown())
            }
            Record::Step { at } => writeln!(out, "[{}{:>4}]", N::STEP, at.shown()),
            Record::Event { text, .. } => writeln!(out, "         ・{text}"),
            Record::State { text, .. } => writeln!(out, "         → {text}"),
            Record::Finished { status, .. } => {
                let detail = finished_detail(status);
                let result = status.result().unwrap_or("");
                let text = if detail.is_empty() {
                    tr!("finished: {result}", "終了: {result}")
                } else {
                    tr!("finished: {result} ({detail})", "終了: {result}({detail})")
                };
                writeln!(out, "         ■ {text}")
            }
        };
    }
}

pub(crate) fn json_str(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub(super) fn jsonl(records: &[Record]) -> String {
    let mut out = String::new();
    for r in records {
        let _ = match r {
            Record::Command {
                line,
                at,
                text,
                iteration,
            } => {
                // repeat で繰り返した行は、何回目か(iteration)と回数(of)を足す
                let rep = iteration.map_or(String::new(), |(i, n)| {
                    format!(r#","iteration":{i},"of":{n}"#)
                });
                writeln!(
                    out,
                    r#"{{"type":"command","line":{line}{rep},{},"text":{}}}"#,
                    at.json(),
                    json_str(text)
                )
            }
            Record::Step { at } => writeln!(out, r#"{{"type":"step",{}}}"#, at.json()),
            Record::Event {
                line,
                at,
                text,
                debug,
            } => writeln!(
                out,
                r#"{{"type":"event","line":{line},{},"text":{},"value":{}}}"#,
                at.json(),
                json_str(text),
                json_str(debug.as_deref().unwrap_or_default())
            ),
            Record::State { line, at, text } => writeln!(
                out,
                r#"{{"type":"state","line":{line},{},"text":{}}}"#,
                at.json(),
                json_str(text)
            ),
            Record::Finished { line, at, status } => {
                // 属性・順位は持つときだけ足す(ログの項目は 0.x の間は増えうる。読む側は知らない項目を無視する)
                let mut extra = String::new();
                if !status.attributes().is_empty() {
                    let items: Vec<String> = status
                        .attributes()
                        .iter()
                        .map(|(n, v)| match v {
                            AttrValue::Int(i) => format!("{}:{i}", json_str(n)),
                            AttrValue::Text(t) => format!("{}:{}", json_str(n), json_str(t)),
                        })
                        .collect();
                    extra.push_str(&format!(r#","attributes":{{{}}}"#, items.join(",")));
                }
                if !status.ranking().is_empty() {
                    let groups: Vec<String> = status
                        .ranking()
                        .iter()
                        .map(|g| {
                            let names: Vec<String> = g.iter().map(|n| json_str(n)).collect();
                            format!("[{}]", names.join(","))
                        })
                        .collect();
                    extra.push_str(&format!(r#","ranking":[{}]"#, groups.join(",")));
                }
                writeln!(
                    out,
                    r#"{{"type":"finished","line":{line},{},"result":{}{extra}}}"#,
                    at.json(),
                    json_str(status.result().unwrap_or(""))
                )
            }
        };
    }
    out
}

/// Puts the attributes and ranking of an ending on one line (`turns=97 by=goblin rank p1>p4>p2=p3`). Empty if there
/// are none.
pub(super) fn finished_detail(status: &Status) -> String {
    let mut parts: Vec<String> = status
        .attributes()
        .iter()
        .map(|(n, v)| format!("{n}={v}"))
        .collect();
    if !status.ranking().is_empty() {
        let ranks: Vec<String> = status.ranking().iter().map(|g| g.join("=")).collect();
        parts.push(tr!("rank {}", "順位 {}", ranks.join(">")));
    }
    parts.join(" ")
}
