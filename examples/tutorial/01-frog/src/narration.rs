//! 表示文言(ルールの外側)。イベントを足すと、ここの match がコンパイルエラーになって追加漏れに気づける。

use crate::frog::data::{lane_at, nest_at, LaneKind, GOAL_Y, H, LANES, W};
use crate::frog::{self, Cause, Crossing, Dir, End, Event, Ignore, Phase, Pos};

use omochabox_runtime::cli::Entry;
use omochabox_runtime::Narrate;

/// CLI・テストが名前で選ぶルール集合の登録表(台本は `scenarios/*.scn`)。
pub const ENTRIES: &[Entry] = &[Entry::new::<FrogText>("frog")];

/// かえるの川わたりの表示。
pub struct FrogText;

fn pos(p: Pos) -> String {
    format!("({},{})", p.x, p.y)
}

fn cause(c: Cause) -> &'static str {
    match c {
        Cause::Car => "車にひかれた",
        Cause::Water => "川に落ちた",
        Cause::Carried => "流されて盤の外へ",
        Cause::Bank => "巣のない岸に着いた",
        Cause::Filled => "うまった巣に入ろうとした",
        Cause::TimeUp => "時間切れ",
    }
}

fn ignore(r: Ignore) -> &'static str {
    match r {
        Ignore::NotStarted => "まだ始めていない",
        Ignore::AlreadyStarted => "もう始めている",
        Ignore::Finished => "もう終わった",
        Ignore::Edge => "盤の外",
    }
}

/// 向きの表記(台本の名前とは別に、画面・説明用)。
pub fn arrow(d: Dir) -> &'static str {
    match d {
        Dir::Up => "↑",
        Dir::Down => "↓",
        Dir::Left => "←",
        Dir::Right => "→",
    }
}

impl Narrate for FrogText {
    type Rules = frog::rules::Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Started { seed } => format!("開始: シード {seed}"),
            Event::Hopped { to } => format!("跳んだ → {}", pos(*to)),
            Event::Carried { to } => format!("流された → {}", pos(*to)),
            Event::Died { cause: c, at } => format!("死んだ: {}({})", cause(*c), pos(*at)),
            Event::Respawned { lives } => format!("手前の岸から(残機 {lives})"),
            Event::NestFilled { nest, bonus: 0 } => format!("巣{nest} をうめた"),
            Event::NestFilled { nest, bonus } => format!("巣{nest} をうめた(とんぼ +{bonus})"),
            Event::DragonflyAppeared { nest } => format!("とんぼが巣{nest} に来た"),
            Event::DragonflyLeft { nest } => format!("とんぼが巣{nest} から去った"),
            Event::Finished { result: End::Clear } => "クリア".into(),
            Event::Finished {
                result: End::GameOver,
            } => "ゲームオーバー".into(),
            Event::Ignored { reason } => format!("(無視: {})", ignore(*reason)),
        }
    }

    fn minor(event: &Event, _: &Crossing) -> bool {
        matches!(event, Event::Carried { .. })
    }

    fn state(s: &Crossing) -> Vec<String> {
        let phase = match s.phase {
            Phase::Ready => "始める前",
            Phase::Playing => "遊んでいる",
            Phase::Finished(End::Clear) => "クリア",
            Phase::Finished(End::GameOver) => "ゲームオーバー",
        };
        let fly = match s.dragonfly {
            Some(f) => format!(" とんぼ 巣{}(残{})", f.nest, f.left),
            None => String::new(),
        };
        let mut out = vec![format!(
            "{phase} t{} 点{} 残機{} 時間{} かえる{}{fly}",
            s.tick,
            s.score,
            s.lives,
            s.time_left,
            pos(s.frog)
        )];
        out.extend(board(s));
        out
    }
}

/// 盤の絵(上が奥)。`F` かえる、`#` 車、`=` 丸太、`~` 水、`O` 空いた巣、`X` うまった巣、`*` とんぼ。
pub fn board(s: &Crossing) -> Vec<String> {
    let mut rows = Vec::new();
    for y in (0..H).rev() {
        let mut row = format!("{y:>3}|");
        for x in 0..W {
            let ch = if s.frog == (Pos { x, y }) && s.phase != Phase::Ready {
                'F'
            } else if y == GOAL_Y {
                match nest_at(x) {
                    Some(n) if s.nests[n] => 'X',
                    Some(n) if s.dragonfly.is_some_and(|f| usize::from(f.nest) == n) => '*',
                    Some(_) => 'O',
                    None => ' ',
                }
            } else if let Some(i) = lane_at(y) {
                match (LANES[i].kind, s.occupied(x, y)) {
                    (LaneKind::Road, true) => '#',
                    (LaneKind::Road, false) => '.',
                    (LaneKind::River, true) => '=',
                    (LaneKind::River, false) => '~',
                }
            } else {
                '.'
            };
            row.push(ch);
        }
        row.push('|');
        rows.push(row);
    }
    rows
}
