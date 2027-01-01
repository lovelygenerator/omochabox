//! ログのレコードを、整形ログ(text / brief)と jsonl にする。

use std::fmt::Write as _;

use omochabox::{AttrValue, Status};

use super::narrate::Narrate;
use super::record::{Block, Record};

/// 人が読む整形ログ。`repeat` で同じ行から続けて同じ中身が出た区間は、1回目だけ出して残りを
/// 「… 同じ行が K 回」の1行に折りたたむ(2回以上続くとき)。
/// 中身の数だけが回ごとに一定の幅で変わる区間(`e1` `e2` … の連番など)は、1回目と最後の回を出し、
/// 間を「… 数だけが一定の幅で変わる行が K 回」の1行に折りたたむ(間が2回以上のとき)。
/// 複数行の `repeat … end` は、1回分の行の組を単位にして同じように折りたたむ。
/// どれも、折りたたんだ行は1回目(と最後の回)から復元できる。jsonl は折りたたまない。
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
            fold.write_note::<N>(&mut out, &log, "同じ", rounds);
            i += rounds * p;
        } else if !same && rounds >= 3 {
            // 最後の回は出して、どこまで変わったかを読めるようにする
            let hidden = rounds - 1;
            fold.write_note::<N>(&mut out, &log, "数だけが一定の幅で変わる", hidden);
            log.write::<N>(&mut out, i + hidden * p, p);
            i += rounds * p;
        }
    }
    out
}

/// 整形ログの行の組(`Block`)と、その中身のレコード。
struct Rounds<'r> {
    records: &'r [Record],
    blocks: &'r [Block],
}

impl Rounds<'_> {
    /// 組(blocks[from..from + p])の中身
    fn signature(&self, from: usize, p: usize) -> Vec<String> {
        self.blocks[from..from + p]
            .iter()
            .flat_map(|b| self.records[b.range.clone()].iter().map(Record::signature))
            .collect()
    }

    /// 組の行番号
    fn lines_of(&self, from: usize, p: usize) -> Vec<usize> {
        self.blocks[from..from + p].iter().map(|b| b.line).collect()
    }

    /// 組を整形ログに書く
    fn write<N: Narrate>(&self, out: &mut String, from: usize, p: usize) {
        for b in &self.blocks[from..from + p] {
            write_records::<N>(out, &self.records[b.range.clone()]);
        }
    }

    /// 組の最初のステップ数
    fn tick_of(&self, from: usize, p: usize) -> Option<u64> {
        self.blocks[from..from + p]
            .iter()
            .flat_map(|b| self.records[b.range.clone()].iter())
            .find_map(Record::tick)
    }

    /// `start` の組(a 回目)の後に、同じ行の組が何回続けて畳めるかと、中身がどれも同じか。
    /// 数だけが回ごとに一定の幅で変わる区間も畳める(増え方は2回目で決まる)。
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

/// 畳む区間(1回目の組の次の組 `from` から)。
struct Fold {
    from: usize,
    /// 1回分の組の行数
    p: usize,
    /// 1回目が何回目か
    first: u64,
    total: u64,
    /// 組の行番号
    lines: Vec<usize>,
}

impl Fold {
    /// 「… {kind}行が K 回(行L a〜b/total、ステップ t1〜t2)」の1行を書く。
    fn write_note<N: Narrate>(&self, out: &mut String, log: &Rounds<'_>, kind: &str, count: usize) {
        let (p, lines) = (self.p, &self.lines);
        // 行の表記: 1行なら「行L」、組なら「行L1〜L2」
        let (place, unit) = if p == 1 {
            (format!("行{}", lines[0]), "行".to_string())
        } else {
            (
                format!("行{}〜{}", lines[0], lines[p - 1]),
                format!("{p}行の組"),
            )
        };
        let last = self.from + (count - 1) * p;
        let ticks = match (log.tick_of(self.from, p), log.tick_of(last, p)) {
            (Some(t1), Some(t2)) if t1 != t2 => format!("、{} {t1}〜{t2}", N::STEP),
            _ => String::new(),
        };
        let _ = writeln!(
            out,
            "         … {kind}{unit}が {count} 回({place} {}〜{}/{}{ticks})",
            self.first + 1,
            self.first + count as u64,
            self.total,
        );
    }
}

/// 中身の文字列の並びを、数字の並び(10進の数)を `#` に置き換えた形と、その数の列に分ける。
/// 大きすぎて読めない数は文字のまま残す。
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
                    Some((i, n)) => format!("行{line} {i}/{n}"),
                    None => format!("行{line}"),
                };
                writeln!(out, "[{}{:>4}] > {text}  ({place})", N::STEP, at.shown())
            }
            Record::Step { at } => writeln!(out, "[{}{:>4}]", N::STEP, at.shown()),
            Record::Event { text, .. } => writeln!(out, "         ・{text}"),
            Record::State { text, .. } => writeln!(out, "         → {text}"),
            Record::Finished { status, .. } => {
                let detail = finished_detail(status);
                let result = status.result().unwrap_or("");
                if detail.is_empty() {
                    writeln!(out, "         ■ 終了: {result}")
                } else {
                    writeln!(out, "         ■ 終了: {result}({detail})")
                }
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

/// 決着の属性と順位を1行の補足にする(`turns=97 by=goblin 順位 p1>p4>p2=p3`)。どちらもなければ空。
pub(super) fn finished_detail(status: &Status) -> String {
    let mut parts: Vec<String> = status
        .attributes()
        .iter()
        .map(|(n, v)| format!("{n}={v}"))
        .collect();
    if !status.ranking().is_empty() {
        let ranks: Vec<String> = status.ranking().iter().map(|g| g.join("=")).collect();
        parts.push(format!("順位 {}", ranks.join(">")));
    }
    parts.join(" ")
}
