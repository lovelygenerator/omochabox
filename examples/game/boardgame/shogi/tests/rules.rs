//! ルールを1つずつ確かめる(ID は SPEC.md)。

use game_boardgame_shogi::bot::{Style, ROSTER};
use game_boardgame_shogi::shogi::rules::{Command, Rules};
use game_boardgame_shogi::shogi::{kifu, Event, Ignore, Move, Piece, Reason, Sfen, Shogi, Side};
use omochabox::Rng;
use omochabox_bot::{ask, Npc};
use omochabox_runtime::testing::{assert_round_trip, Driver};

fn from(sfen: &str) -> Driver<'static, Rules> {
    Driver::new(sfen.parse::<Sfen>().unwrap().into())
}

fn end(d: &Driver<'_, Rules>) -> Option<(Option<Side>, Reason)> {
    d.state().end.map(|e| (e.winner, e.reason))
}

fn ignored(d: &mut Driver<'_, Rules>, line: &str) -> Option<Ignore> {
    match d.line(line) {
        [Event::Ignored { reason }] => Some(*reason),
        _ => None,
    }
}

/// 駒の並び(`7g+P` の形。升と SFEN の文字)から、先手の番の SFEN を作る。
fn board(men: &str) -> String {
    let find = |file: u8, rank: char| {
        let at = format!("{file}{rank}");
        men.split(' ').find_map(|m| m.strip_prefix(at.as_str()))
    };
    let row = |rank| {
        let cells = (1..=9).rev().map(|file| find(file, rank).unwrap_or("1"));
        cells.collect::<String>()
    };
    let rows: Vec<String> = ('a'..='i').map(row).collect();
    format!("{} b - 1", rows.join("/"))
}

/// 仕様: R-010
#[test]
fn 取った成駒は元の種類に戻って持ち駒になる() {
    let mut d = from(&board("5aK 9ik 5d+p 5eR"));
    d.line("move 5e5d");
    let p = &d.state().position;
    assert_eq!(p.hands.count(Side::Sente, Piece::Pawn), 1);
    assert_eq!(p.hands.iter(Side::Sente).count(), 1);
    assert_eq!(p.hands.iter(Side::Gote).count(), 0);
}

/// 仕様: K-04・K-05
#[test]
fn 後手の打てない升は先手と上下が逆になる() {
    let sfen = "4k4/4p4/9/9/9/9/9/9/4K4 w nlp 2";
    for (mv, why) in [
        ("N*1h", Some(Ignore::DeadEnd)),
        ("N*1i", Some(Ignore::DeadEnd)),
        ("N*1b", None),
        ("L*1i", Some(Ignore::DeadEnd)),
        ("L*1a", None),
        ("P*1i", Some(Ignore::DeadEnd)),
        ("P*5e", Some(Ignore::TwoPawns)),
        ("P*1a", None),
    ] {
        assert_eq!(ignored(&mut from(sfen), &format!("move {mv}")), why, "{mv}");
    }
}

/// 仕様: K-06
#[test]
fn 打ち歩詰めは応手が1つでもあれば当てはまらない() {
    for (sfen, why) in [
        ("7nk/9/8G/9/9/9/9/9/4K4 b P 1", Some(Ignore::PawnDropMate)),
        // 歩に紐が付いていないので、玉が取れる
        ("7nk/9/9/8N/9/9/9/9/4K4 b P 1", None),
        // 銀が歩を取れる
        ("7sk/9/8G/9/9/9/9/9/4K4 b P 1", None),
        // 2一へ逃げられる
        ("8k/9/8G/9/9/9/9/9/4K4 b P 1", None),
        // 歩を取れる金が飛車に縛られていて動けない
        ("R6gk/9/8G/9/9/9/9/9/4K4 b P 1", Some(Ignore::PawnDropMate)),
    ] {
        assert_eq!(ignored(&mut from(sfen), "move P*1b"), why, "{sfen}");
    }
}

/// 仕様: R-020
#[test]
fn 千日手は持ち駒と手番まで同じ局面だけを数える() {
    let mut d = Driver::<Rules>::new(Shogi::default());
    let round = ["move 4i4h", "move 6a6b", "move 4h4i", "move 6b6a"];
    d.lines(round);
    assert_eq!(d.state().repeats(), 2);
    d.lines(round);
    // 盤は同じでも、角を持つと別の局面
    let held = from("4k4/9/9/9/9/9/9/9/4K4 b B 1").state().position.clone();
    let other = from("4k4/9/9/9/9/9/9/9/4K4 b b 1").state().position.clone();
    assert_ne!(held, other);
    assert_eq!(end(&d), None);
    d.lines(round);
    assert_eq!(end(&d), Some((None, Reason::Repetition)));
}

/// 仕様: K-08(後手が王手を続けても、先手の負けにはならない)
#[test]
fn 後手の連続王手は後手の負け() {
    let mut d = from("k8/9/9/9/4r4/9/9/9/4K4 b - 1");
    for _ in 0..3 {
        d.lines(["move 5i4i", "move 5e4e", "move 4i5i", "move 4e5e"]);
    }
    assert_eq!(end(&d), Some((Some(Side::Sente), Reason::PerpetualCheck)));
}

/// 仕様: R-030・K-07
#[test]
fn 宣言の点は敵陣の駒と持ち駒だけを数える() {
    // 自陣の飛は数えない
    let p = from("+P+P+P+P+P+P+P+P+P/4KG3/9/9/9/9/9/8R/4k4 b RBP 1");
    assert_eq!(p.state().position.camp(Side::Sente), (10 + 11, 10));
    // 成った大駒も 5 点
    let p = from("+P+P+P+P+P+P+P+P+P/4K+R3/9/9/9/9/9/9/4k4 b - 1");
    assert_eq!(p.state().position.camp(Side::Sente), (9 + 5, 10));
    // 後手の敵陣は 7〜9 段目
    let p = from("4K4/9/9/9/9/9/9/4kg3/+p+p+p+p+p+p+p+p+p w 2r2bp 2");
    let end = p.state().declaration().unwrap();
    assert_eq!(
        (end.winner, end.reason),
        (Some(Side::Gote), Reason::Declaration)
    );
}

/// 仕様: 6 章。例は日本将棋連盟の「棋譜の表記方法」の図による。
#[test]
fn 同じ升へ動ける駒の書き分けが連盟の例と合う() {
    for (men, moves) in [
        // 金: 上・寄・引
        ("9cG 7bG 1aK 1ik", "9c8b 金上 7b8b 金寄"),
        ("4cG 3aG 9iK 9ak", "4c3b 金上 3a3b 金引"),
        ("5fG 4eG 9iK 9ak", "5f5e 金上 4e5e 金寄"),
        ("8iS 7gS 1iK 1ak", "8i8h 銀上 7g8h 銀引"),
        // 左・右・直
        ("9bG 7bG 1iK 5ek", "9b8a 金左 7b8a 金右"),
        ("3bG 1bG 9iK 9ek", "3b2b 金左 1b2b 金右"),
        ("6eS 4eS 9iK 9ak", "6e5f 銀左 4e5f 銀右"),
        ("8iG 7iG 1iK 1ak", "8i7h 金左 7i7h 金直"),
        ("3iS 2iS 9iK 9ak", "3i3h 銀直 2i3h 銀右"),
        // 3枚以上
        ("6cG 5cG 4cG 9iK 9ek", "6c5b 金左 5c5b 金直 4c5b 金右"),
        (
            "7i+P 8i+P 9i+P 9h+P 8g+P 1iK 1ak",
            "7i8h と右 8i8h と直 9i8h と左上 9h8h と寄 8g8h と引",
        ),
        (
            "2iS 1gS 3iS 3gS 9iK 9ak",
            "2i2h 銀直 1g2h 銀右 3i2h 銀左上 3g2h 銀左引",
        ),
        // 龍・馬は「直」を使わない
        ("9a+R 8d+R 1iK 1ek", "9a8b 龍引 8d8b 龍上"),
        ("2c+R 5b+R 9iK 9ek", "2c4c 龍寄 5b4c 龍引"),
        ("5e+R 1e+R 9iK 9ak", "5e3e 龍左 1e3e 龍右"),
        ("9i+R 8i+R 5hK 1ak", "9i8h 龍左 8i8h 龍右"),
        ("2h+R 1i+R 6iK 9ak", "2h1g 龍左 1i1g 龍右"),
        ("9a+B 8a+B 1iK 4dk", "9a8b 馬左 8a8b 馬右"),
        ("9e+B 6c+B 1iK 1ak", "9e8e 馬寄 6c8e 馬引"),
        ("1a+B 3d+B 9iK 9dk", "1a1b 馬引 3d1b 馬上"),
        ("9i+B 5i+B 1iK 1dk", "9i7g 馬左 5i7g 馬右"),
        ("4g+B 1h+B 9iK 9ak", "4g2i 馬左 1h2i 馬右"),
    ] {
        let p = board(men).parse::<Sfen>().unwrap().position;
        let words: Vec<&str> = moves.split(' ').collect();
        for pair in words.chunks(2) {
            let text = kifu(&p, pair[0].parse().unwrap(), None);
            // 「▲５二」の後ろ。成る・成らないはここでは見ない
            let tail: String = text.chars().skip(3).collect();
            assert_eq!(tail.trim_end_matches("不成"), pair[1], "{men}: {text}");
        }
    }
}

/// 仕様: 6 章
#[test]
fn 打つ手は盤の同じ駒も動けるときだけ打と書く() {
    let text = |mv: &str| {
        let p = from("4k4/9/9/9/9/9/4G4/9/4K4 b G 1")
            .state()
            .position
            .clone();
        kifu(&p, mv.parse().unwrap(), None)
    };
    assert_eq!(text("G*5f"), "▲５六金打");
    assert_eq!(text("G*1e"), "▲１五金");
    assert_eq!(text("5g5f"), "▲５六金");
}

#[test]
fn 正しくない局面と手の表記は読めない() {
    for bad in [
        "",
        "9/9/9/9/9/9/9/9/9 b - 1",
        "4k4/9/9/9/9/9/9/9/4K4 b -",
        "4k4/9/9/9/9/9/9/9/4K4 x - 1",
        "4k4/9/9/9/9/9/9/9/4K4 b - 0",
        "4k4/9/9/9/9/9/9/9/4K4 b - 501",
        "4k4/9/9/9/9/9/9/9/4K5 b - 1",
        "4k4/9/9/9/9/9/9/4K4 b - 1",
        "4+k4/9/9/9/9/9/9/9/4K4 b - 1",
        "4k3+/9/9/9/9/9/9/9/4K4 b - 1",
        // 持ち駒
        "4k4/9/9/9/9/9/9/9/4K4 b K 1",
        "4k4/9/9/9/9/9/9/9/4K4 b 1P 1",
        "4k4/9/9/9/9/9/9/9/4K4 b PP 1",
        "4k4/9/9/9/9/9/9/9/4K4 b 2 1",
        "4k4/9/9/9/9/9/9/9/4K4 b 3R 1",
        // 二歩・行き所のない駒・取れる玉
        "4k4/9/4P4/9/4P4/9/9/9/4K4 b - 1",
        "P3k4/9/9/9/9/9/9/9/4K4 b - 1",
        "4k4/N8/9/9/9/9/9/9/4K4 b - 1",
        "4k4/4R4/9/9/9/9/9/9/4K4 b - 1",
    ] {
        assert!(bad.parse::<Sfen>().is_err(), "{bad}");
    }
    for bad in [
        "", "7g", "7g7j", "0g7f", "7g7f=", "7g7f++", "K*5e", "p*5e", "P*", "P*5e+", "PP*5e",
        "歩*5e", "７g7f",
    ] {
        assert!(bad.parse::<Move>().is_err(), "{bad}");
    }
    for line in [
        "4k4/9/9/9/9/9/9/9/4K4 w 2RB3p 12",
        "4k4/9/9/9/9/9/9/9/4K4 b 10P8p 500",
    ] {
        let sfen: Sfen = line.parse().unwrap();
        assert_eq!(sfen.to_string(), line);
        assert_round_trip::<Rules>(Command::Setup { sfen });
    }
}

/// 仕様: 10 章(対戦相手)
#[test]
fn 対戦相手は合法手だけを返し_強い段は1手詰めを指し_ただで取られる手を避ける() {
    let strong = ["expert", "hunter", "guard", "counter"];
    let choose = |npc: &Npc<Style>, seed, state: &Shogi| match ask(
        &mut { *npc },
        &mut Rng::new(seed),
        state,
        &Side::Sente,
    ) {
        Some(Command::Move { mv }) => mv,
        other => panic!("{}: {other:?}", npc.name),
    };
    let start = Shogi::default();
    let legal = start.legal_moves();
    let mate = from("7nk/9/8G/9/9/9/9/9/4K4 b G 1");
    // 5四の歩は金に守られている
    let bait = from("4k4/9/4g4/4p4/9/9/9/4R4/3K5 b - 1");
    for npc in ROSTER {
        for seed in 0..5 {
            assert!(legal.contains(&choose(npc, seed, &start)), "{}", npc.name);
            if strong.contains(&npc.name) {
                let mv = choose(npc, seed, mate.state());
                let mates: [Move; 2] = ["G*2b", "G*1b"].map(|mv| mv.parse().unwrap());
                assert!(mates.contains(&mv), "{}", npc.name);
                let mv = choose(npc, seed, bait.state());
                assert_ne!(mv, "5h5d".parse().unwrap(), "{}", npc.name);
            }
        }
    }
}
