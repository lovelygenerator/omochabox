//! 見る人ごとの表示(R-096)。審判・観戦者・席の視点で、伏せる項目だけが違う。
//! 見え方はルールの側(`Visibility for Rules`)が決め、1つの登録 `frontier` を役割(`render_as`)で流す。

mod common;

use common::{finish_setup, must};
use game_boardgame_frontier::frontier::rules::{Command, Rules};
use game_boardgame_frontier::frontier::{
    geometry, Config, Game, HexId, Layout, Phase, PlanKind, Seat, Victim,
};
use game_boardgame_frontier::ENTRIES;
use omochabox::RuleSet;
use omochabox_runtime::cli::find;
use omochabox_runtime::Format;

/// 初期配置(決まった手順)→ p1 が 7 を出して p2 から奪う → 記念碑を買う、の台本。
fn script(players: u8) -> String {
    let config = Config {
        players,
        seed: 1,
        layout: Layout::Fixed,
        target: 10,
        max_turns: 0,
    };
    let mut lines = vec![Rules::format_command(&Command::Setup {
        seat: Seat::P1,
        players,
        seed: 1,
        layout: Layout::Fixed,
        target: 10,
        max_turns: 0,
    })];
    // 初期配置のコマンドを集める
    let mut g = Game::new(config);
    let done = finish_setup(g.clone());
    let mut placed = Vec::new();
    for (i, b) in done.vertices.iter().enumerate() {
        if b.is_some() {
            placed.push(i);
        }
    }
    while g.turn == 0 {
        let me = game_boardgame_frontier::frontier::waiting_for(&g)[0];
        let c = game_boardgame_frontier::frontier::choices(
            &game_boardgame_frontier::frontier::view(
                &g,
                Some(game_boardgame_frontier::frontier::Role::Seat(me)),
            ),
            me,
        )
        .into_iter()
        .next()
        .unwrap();
        lines.push(Rules::format_command(&c));
        g = must(g, c).0;
    }
    let p2_hex = (0..19)
        .find(|&h| {
            HexId::from_index(h) != g.storm
                && geometry().corners[h]
                    .iter()
                    .any(|&v| g.vertices[v].is_some_and(|b| b.owner == Seat::P2))
        })
        .map(HexId::from_index)
        .unwrap();
    for c in [
        Command::Grant {
            seat: Seat::P1,
            cards: "cloth=1,water=1,copper=1".parse().unwrap(),
        },
        Command::Stack {
            kind: PlanKind::Monument,
        },
        Command::Rig { a: 3, b: 4 },
        Command::Roll { seat: Seat::P1 },
        Command::Raid {
            seat: Seat::P1,
            at: p2_hex,
            victim: Victim::Seat(Seat::P2),
        },
        Command::Buy { seat: Seat::P1 },
    ] {
        lines.push(Rules::format_command(&c));
        g = must(g, c).0;
    }
    assert_eq!(g.phase, Phase::Main);
    lines.push("show".to_string());
    lines.join("\n") + "\n"
}

/// 役割 `role`(`None` は審判)から見たログ。
fn render(role: Option<&str>, source: &str, format: Format) -> String {
    let entry = find(ENTRIES, "frontier").expect("frontier が登録されていない");
    match role {
        Some(role) => entry.render_as(source, format, role).unwrap(),
        None => entry.render(source, format),
    }
    .unwrap()
}

#[test]
fn 登録は1つで_役割を選べる() {
    let names: Vec<&str> = ENTRIES.iter().map(|e| e.name).collect();
    assert_eq!(names, ["frontier"]);
    let entry = find(ENTRIES, "frontier").unwrap();
    assert!(entry.has_roles());
    let source = script(4);
    for role in ["spectator", "p1", "p2", "p3", "p4"] {
        assert!(
            entry.render_as(&source, Format::Text, role).is_ok(),
            "{role}"
        );
    }
    assert!(entry.render_as(&source, Format::Text, "referee").is_err());
    assert!(entry.render_as(&source, Format::Text, "p5").is_err());
}

#[test]
fn 役割の一覧は観戦者と人数の内の席() {
    use game_boardgame_frontier::frontier::rules::Rules;
    use game_boardgame_frontier::frontier::{Config, Role};
    use omochabox::Visibility;
    let g = Game::new(Config {
        players: 3,
        ..Config::default()
    });
    let roles: Vec<String> = Rules::roles(&g).iter().map(Role::to_string).collect();
    assert_eq!(roles, ["spectator", "p1", "p2", "p3"]);
    for r in &roles {
        assert_eq!(&r.parse::<Role>().unwrap().to_string(), r);
    }
}

#[test]
fn 審判は全部_観戦者は奪った札と買った札を伏せ_仕込みを出さない() {
    let source = script(4);
    let referee = render(None, &source, Format::Text);
    let watch = render(Some("spectator"), &source, Format::Text);
    let p1 = render(Some("p1"), &source, Format::Text);
    let p2 = render(Some("p2"), &source, Format::Text);
    let p3 = render(Some("p3"), &source, Format::Text);

    // 審判
    assert!(referee.contains("p1 が p2 から ") && referee.contains(" を奪った"));
    assert!(referee.contains("p1 が計画カード monument を買った"));
    assert!(referee.contains("[仕込み]"));
    assert!(
        referee.contains("> grant ") && referee.contains("> stack ") && referee.contains("> rig ")
    );
    assert!(referee.contains("シード1 "));
    assert!(referee.contains("山札の並び: "));
    // 観戦者
    assert!(watch.contains("p1 が p2 から 1 枚奪った"));
    assert!(watch.contains("p1 が計画カードを 1 枚買った"));
    assert!(!watch.contains("[仕込み]"));
    assert!(!watch.contains("monument"));
    assert!(!watch.contains("山札の並び"));
    // 仕込みのコマンドの行とシードは審判だけ
    for log in [&watch, &p1, &p2, &p3] {
        assert!(!log.contains("> grant ") && !log.contains("> stack ") && !log.contains("> rig "));
        assert!(log.contains("卓を設定: 4人 盤 fixed") && !log.contains("シード"));
    }
    // 席: 奪った席・奪われた席は札が見える。買った札は本人だけ
    assert!(p1.contains(" を奪った") && p1.contains("monument を買った"));
    assert!(p2.contains(" を奪った") && p2.contains("計画カードを 1 枚買った"));
    assert!(p3.contains("p1 が p2 から 1 枚奪った") && p3.contains("計画カードを 1 枚買った"));
    assert!(!p2.contains("monument") && !p3.contains("monument"));
    assert!(!p1.contains("[仕込み]"));
}

#[test]
fn 観戦者の_show_は手札と計画カードを枚数だけ_得点を公開の得点だけ出す() {
    let source = script(4);
    let watch = render(Some("spectator"), &source, Format::Text);
    let p1 = render(Some("p1"), &source, Format::Text);
    let seat_lines = |log: &str, seat: &str| -> Vec<String> {
        log.lines()
            .map(|l| l.trim_start().trim_start_matches("→ ").to_string())
            .filter(|l| l.starts_with(&format!("{seat}  ")))
            .collect()
    };
    for l in seat_lines(&watch, "p1")
        .iter()
        .chain(seat_lines(&watch, "p2").iter())
    {
        assert!(!l.contains('='), "観戦者に手札の種類: {l}");
        assert!(l.contains("公開 "), "{l}");
    }
    // p1 の視点: 自分の行は種類まで、他人の行は観戦者と同じ
    let own = seat_lines(&p1, "p1");
    assert!(
        own.iter().any(|l| l.contains("monument(今の手番)")),
        "{own:?}"
    );
    assert_eq!(seat_lines(&p1, "p2"), seat_lines(&watch, "p2"));
}

#[test]
fn 伏せた形の_jsonl_の値は伏せる項目を含めない() {
    let source = script(4);
    let watch = render(Some("spectator"), &source, Format::JsonLines);
    let p3 = render(Some("p3"), &source, Format::JsonLines);
    let referee = render(None, &source, Format::JsonLines);
    for log in [&watch, &p3] {
        assert!(
            log.contains("Stole { thief: p1, victim: p2, card: None }"),
            "{log}"
        );
        assert!(log.contains("Bought { seat: p1, kind: None }"));
        assert!(log.contains("seed: None"));
        assert!(
            !log.contains("card: Some")
                && !log.contains("kind: Some")
                && !log.contains("seed: Some")
        );
        assert!(!log.contains("Granted") && !log.contains("Rigged") && !log.contains("Stacked"));
    }
    assert!(referee.contains("kind: Some(monument)") && referee.contains("card: Some("));
    assert!(referee.contains("seed: Some(1)"));
}

#[test]
fn 人数の外の席の視点は_show_でその席はないと出し_イベントは観戦者と同じ() {
    let source = script(3);
    let p4 = render(Some("p4"), &source, Format::Text);
    let watch = render(Some("spectator"), &source, Format::Text);
    assert!(p4.contains("p4 その席はない"));
    let events = |log: &str| -> Vec<String> {
        log.lines()
            .filter(|l| !l.contains("その席はない") && !l.starts_with("  "))
            .map(|l| l.to_string())
            .collect()
    };
    assert_eq!(events(&p4), events(&watch));
}

// ---------------------------------------------------------------------------
// 台本を観戦者・席の視点で流し、コマンドの行も含め全行を検査する。
// - 仕込みなしの実際の遊び(scenarios/{watch,p1,p4}_play.scn)
// - 仕込みのある見え方の台本(scenarios/{watch,p1,p3,p4}_secret.scn・p4_outside.scn)
// - 無視の理由を出す台本(scenarios/ignored.scn。審判の台本を各役割で流す)
// 伏せるべき値(R-096・6章・I-10): 仕込みの行と引数、他人の手札の資源の内訳、計画カードの種類、
// 奪った札の種類、シード、他人の無視(Ignored)
// ---------------------------------------------------------------------------

fn play_source(file: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("scenarios")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

const RESOURCES: [&str; 5] = ["salt", "spice", "cloth", "water", "copper"];
const KINDS: [&str; 5] = ["guard", "paving", "plenty", "hoard", "monument"];

/// 席 `me`(観戦者は None)に見せてはいけない値が、全行(コマンドの行・イベント・show)に出ないことを確かめる。
fn assert_hidden(log: &str, me: Option<&str>, format_name: &str) {
    let mine = |s: &str| me.is_some_and(|m| s == m);
    for line in log.lines() {
        let l = line.trim_start();
        // 仕込みの行(コマンドの行・jsonl の command)と仕込みの出来事は審判だけ
        assert!(
            !l.contains("grant ")
                && !l.contains("rig ")
                && !l.contains("stack ")
                && !l.contains("仕込み")
                && !l.contains("Granted")
                && !l.contains("Rigged")
                && !l.contains("Stacked"),
            "{format_name}: 仕込み {line}"
        );
        assert!(!l.contains("山札の並び"), "{format_name}: {line}");
        // シードは審判だけ(イベントの文言と値。setup のコマンドの行の引数は伏せられない)
        assert!(
            !l.contains("シード") && !l.contains("seed: Some"),
            "{format_name}: シード {line}"
        );
        // 無視: 出した本人だけ
        if let Some(rest) = l.split("(無視: ").nth(1) {
            assert!(
                me.is_some_and(|m| rest.starts_with(&format!("{m} "))),
                "{format_name}: 他人の無視 {line}"
            );
        }
        if let Some(rest) = l.split("Ignored { seat: ").nth(1) {
            assert!(
                me.is_some_and(|m| rest.starts_with(&format!("Some({m})"))),
                "{format_name}: 他人の無視 {line}"
            );
        }
        // 奪った札: 当事者以外は種類を見ない
        if l.contains("奪った") && !l.contains("\"value\"") {
            let words: Vec<&str> = l.split_whitespace().collect();
            // 「<thief> が <victim> から <札> を奪った」/「… から 1 枚奪った」
            let i = words.iter().position(|w| *w == "から").unwrap();
            let (thief, victim) = (words[i - 3].trim_start_matches('・'), words[i - 1]);
            let open = words[i + 1] != "1";
            assert_eq!(open, mine(thief) || mine(victim), "{format_name}: {line}");
        }
        // 買った札: 本人以外は種類を見ない
        if l.contains("計画カード") && l.contains("買った") && !l.contains("\"value\"") {
            let buyer = l
                .split_whitespace()
                .next()
                .unwrap()
                .trim_start_matches('・');
            let open = KINDS.iter().any(|k| l.contains(k));
            assert_eq!(open, mine(buyer), "{format_name}: {line}");
        }
        // show: 他人の行は資源の内訳・計画カードの種類を出さない
        if let Some(rest) = l.strip_prefix("→ ") {
            if rest.starts_with('p') && rest[1..].starts_with(|c: char| c.is_ascii_digit()) {
                let seat = &rest[..2];
                if !mine(seat) {
                    assert!(
                        !RESOURCES.iter().any(|r| rest.contains(r))
                            && !KINDS.iter().any(|k| rest.contains(k)),
                        "{format_name}: {line}"
                    );
                }
            }
        }
        // jsonl の値(伏せた値は None)
        if l.contains("\"value\"") {
            if let Some(rest) = l.split("Stole { thief: ").nth(1) {
                let thief = &rest[..2];
                let victim = &rest[rest.find("victim: ").unwrap() + 8..][..2];
                assert_eq!(
                    l.contains("card: Some"),
                    mine(thief) || mine(victim),
                    "{format_name}: {line}"
                );
                assert!(
                    l.contains("card: Some") || l.contains("card: None"),
                    "{format_name}: {line}"
                );
            }
            if let Some(rest) = l.split("Bought { seat: ").nth(1) {
                assert_eq!(
                    l.contains("kind: Some"),
                    mine(&rest[..2]),
                    "{format_name}: {line}"
                );
            } else {
                assert!(!l.contains("kind:"), "{format_name}: {line}");
            }
            if !l.contains("Stole {") {
                assert!(!l.contains("card:"), "{format_name}: {line}");
            }
        }
    }
}

/// 台本・役割・その役割の席(観戦者は None)。
const VIEWS: [(&str, &str, Option<&str>); 8] = [
    ("watch_play.scn", "spectator", None),
    ("p1_play.scn", "p1", Some("p1")),
    ("p4_play.scn", "p4", Some("p4")),
    ("watch_secret.scn", "spectator", None),
    ("p1_secret.scn", "p1", Some("p1")),
    ("p3_secret.scn", "p3", Some("p3")),
    ("p4_secret.scn", "p4", Some("p4")),
    ("p4_outside.scn", "p4", Some("p4")),
];

#[test]
fn 観戦者と席の台本で_伏せるべき値が出ない_text_と_jsonl_の全行() {
    for (file, role, me) in VIEWS {
        let source = play_source(file);
        let text = render(Some(role), &source, Format::Text);
        let json = render(Some(role), &source, Format::JsonLines);
        if file.ends_with("_play.scn") {
            // 奪いも購入も実際に起きている(検査が空振りしない)
            assert!(text.matches("奪った").count() >= 3, "{file}");
        }
        assert!(text.contains("買った"), "{file}");
        // 審判のログには伏せる値がある(検査が空振りしない)
        let referee = render(None, &source, Format::Text);
        assert!(referee.contains("シード"), "{file}");
        if source
            .lines()
            .any(|l| l.starts_with("grant ") || l.starts_with("stack "))
        {
            assert!(
                referee.contains("> grant ") || referee.contains("> stack "),
                "{file}"
            );
        }
        assert_hidden(&text, me, &format!("{file} text"));
        assert_hidden(&json, me, &format!("{file} jsonl"));
    }
}

/// 審判のログから、仕込みのコマンド(`grant` / `stack` / `rig`)の行に続くイベントを除く。
/// 仕込みから出たイベントは、対象の席にも見せない。
fn without_staged(log: &str) -> String {
    let mut staged = false;
    let mut kept = String::new();
    for line in log.lines() {
        if line.starts_with('[') {
            staged = ["> grant ", "> stack ", "> rig "]
                .iter()
                .any(|c| line.contains(c));
        }
        if !staged {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept
}

#[test]
fn 無視は出した本人と審判だけに見える_仕込みの無視は審判だけ() {
    let source = play_source("ignored.scn");
    let referee = render(None, &source, Format::Text);
    let unstaged = without_staged(&referee);
    let count = |log: &str, seat: &str| log.matches(&format!("(無視: {seat} ")).count();
    // 席を取らない仕込みの無視(「(無視: 」の直後が席でない)
    let unseated = |log: &str| {
        log.matches("(無視: ").count()
            - ["p1", "p2", "p3", "p4"]
                .iter()
                .map(|s| count(log, s))
                .sum::<usize>()
    };
    assert!(unseated(&referee) > 0, "仕込みの無視が台本にない");
    for role in ["spectator", "p1", "p2", "p3", "p4"] {
        let text = render(Some(role), &source, Format::Text);
        let json = render(Some(role), &source, Format::JsonLines);
        let me = (role != "spectator").then_some(role);
        assert_hidden(&json, me, &format!("{role} jsonl"));
        for seat in ["p1", "p2", "p3", "p4"] {
            let want = if me == Some(seat) {
                count(&unstaged, seat)
            } else {
                0
            };
            assert_eq!(count(&text, seat), want, "{role} から見た {seat} の無視");
        }
        assert_eq!(unseated(&text), 0, "{role} に仕込みの無視");
    }
    assert!(count(&referee, "p2") > 0 && count(&referee, "p3") > 0);
    // 仕込み(`grant p2 spice=2`)から出た p2 の無視は、p2 にも見えない
    assert!(count(&referee, "p2") > count(&unstaged, "p2"));
}

#[test]
fn 仕込みなしの遊びで_観戦者に伏せられ_当事者には見える() {
    let w = render(
        Some("spectator"),
        &play_source("watch_play.scn"),
        Format::Text,
    );
    let p1 = render(Some("p1"), &play_source("p1_play.scn"), Format::Text);
    let p4 = render(Some("p4"), &play_source("p4_play.scn"), Format::Text);
    // 観戦者は札の種類を一度も見ない
    assert!(w.contains("1 枚奪った") && !w.contains(" を奪った"));
    assert!(w.contains("計画カードを 1 枚買った"));
    // p1 は自分が関わった奪いで種類を見る。p1 が買った札は種類まで見える
    assert!(p1.contains("p1 が p4 から copper を奪った"));
    assert!(p1.contains("p1 が計画カード monument を買った"));
    // p4 は p1 に奪われた札を見る。p1 が買った札は見えない
    assert!(p4.contains("p1 が p4 から copper を奪った"));
    assert!(p4.contains("p1 が計画カードを 1 枚買った"));
    assert!(p4.contains("p4 が計画カード plenty を買った"));
}
