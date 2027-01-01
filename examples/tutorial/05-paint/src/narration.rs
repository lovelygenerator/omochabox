//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。

use crate::paint::{self, Cell, Dir, Event, Ignore, Paint, Phase, Pos, Seat, H, W};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
pub const ENTRIES: &[Entry] = &[Entry::new::<PaintText>("paint")];

/// 2人の陣取りの表示。
pub struct PaintText;

fn pos(p: Pos) -> String {
    format!("({},{})", p.x, p.y)
}

fn dir(d: Dir) -> &'static str {
    match d {
        Dir::Up => "上",
        Dir::Down => "下",
        Dir::Left => "左",
        Dir::Right => "右",
    }
}

fn ignore(r: Ignore) -> &'static str {
    match r {
        Ignore::NotStarted => "まだ始めていない",
        Ignore::AlreadyStarted => "もう始めている",
        Ignore::Finished => "もう終わった",
        Ignore::Cooldown => "ダッシュはまだ使えない",
        Ignore::Dashing => "ダッシュ中",
    }
}

impl Narrate for PaintText {
    type Rules = paint::rules::Rules;
    const STEP: &'static str = "t";

    fn event(e: &Event) -> String {
        match e {
            Event::Started { seed } => format!("開始: シード {seed}"),
            Event::Steered { seat, dir: d } => format!("{seat} は次に{}へ", dir(*d)),
            Event::Dashed { seat } => format!("{seat} がダッシュ"),
            Event::Painted {
                seat,
                at,
                from: Some(f),
            } => format!("{seat} が {} を塗った({f} から奪った)", pos(*at)),
            Event::Painted {
                seat,
                at,
                from: None,
            } => format!("{seat} が {} を塗った", pos(*at)),
            Event::Blocked { seat } => format!("{seat} は進めなかった"),
            Event::Bumped => "2本がぶつかった".into(),
            Event::Finished { p1, p2 } => format!("時間切れ: p1 {p1} マス / p2 {p2} マス"),
            Event::Ignored { reason } => format!("(無視: {})", ignore(*reason)),
        }
    }

    fn minor(e: &Event, _: &Paint) -> bool {
        matches!(
            e,
            Event::Steered { .. } | Event::Painted { .. } | Event::Blocked { .. }
        )
    }

    fn state(s: &Paint) -> Vec<String> {
        let phase = match s.phase {
            Phase::Ready => "始める前",
            Phase::Playing => "対戦中",
            Phase::Finished => "決着",
        };
        let brush = |seat: Seat| {
            let b = s.brush(seat);
            let mut t = format!("{seat} {}{}", pos(b.at), dir(b.dir));
            if b.next_dir != b.dir {
                t.push_str(&format!("→{}", dir(b.next_dir)));
            }
            if b.dash > 0 {
                t.push_str(&format!(" ダッシュ{}", b.dash));
            } else if b.cooldown > 0 {
                t.push_str(&format!(" 待ち{}", b.cooldown));
            }
            t
        };
        let mut out = vec![format!(
            "{phase} t{} / p1 {} マス・p2 {} マス / {} / {}",
            s.tick,
            s.count(Seat::P1),
            s.count(Seat::P2),
            brush(Seat::P1),
            brush(Seat::P2)
        )];
        out.extend(board(s));
        out
    }
}

/// 盤の絵(上が y = 11)。`A` `B` 筆、`a` `b` 塗ったマス、`#` 岩、`.` 空き。
pub fn board(s: &Paint) -> Vec<String> {
    (0..H)
        .rev()
        .map(|y| {
            let row: String = (0..W)
                .map(|x| {
                    let p = Pos { x, y };
                    if s.phase != Phase::Ready {
                        if s.brush(Seat::P1).at == p {
                            return 'A';
                        }
                        if s.brush(Seat::P2).at == p {
                            return 'B';
                        }
                    }
                    match s.cell(p) {
                        Cell::Empty => '.',
                        Cell::Rock => '#',
                        Cell::Painted(Seat::P1) => 'a',
                        Cell::Painted(_) => 'b',
                    }
                })
                .collect();
            format!("{y:>4}|{row}|")
        })
        .collect()
}
