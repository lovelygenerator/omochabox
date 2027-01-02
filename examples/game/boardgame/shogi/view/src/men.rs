//! 駒と漢字の絵。既定のフォントに漢字がないので、駒と棋譜に使う字だけを抜き出したフォントを持つ。
//!
//! `assets/ShipporiMincho-Bold-subset.ttf` は Shippori Mincho(SIL Open Font License 1.1。`assets/OFL.txt`)から、
//! fonttools の次のコマンドで作った:
//! `pyftsubset ShipporiMincho-Bold.ttf --layout-features='' --no-hinting --text='歩香桂銀金角飛王玉と杏圭全馬龍成不同打右左直上引寄▲△１２３４５６７８９一二三四五六七八九'`

use game_boardgame_shogi::shogi::{name, Man, Piece, Side};
use macroquad::prelude::*;

const KANJI: &[u8] = include_bytes!("../assets/ShipporiMincho-Bold-subset.ttf");

const WOOD: Color = Color::new(0.96, 0.84, 0.60, 1.0);
const EDGE: Color = Color::new(0.36, 0.24, 0.12, 1.0);
const INK: Color = Color::new(0.10, 0.08, 0.06, 1.0);
const RED: Color = Color::new(0.75, 0.10, 0.08, 1.0);

/// 漢字のフォント。
pub fn load_kanji() -> Font {
    load_ttf_font_from_bytes(KANJI).expect("the bundled font is valid")
}

/// 駒に書く1字。成った銀・桂・香は略字。
fn letter(man: Man) -> &'static str {
    match (man.piece, man.promoted) {
        (Piece::Silver, true) => "全",
        (Piece::Knight, true) => "圭",
        (Piece::Lance, true) => "杏",
        // 慣習にならい、先手を玉、後手を王にする
        (Piece::King, _) if man.side == Side::Gote => "王",
        (piece, promoted) => name(piece, promoted),
    }
}

/// 五角形。座標は升の中心を原点、升の幅を1とする(下が正)。
const SHAPE: [(f32, f32); 5] = [
    (0.0, -0.45),
    (0.31, -0.32),
    (0.40, 0.43),
    (-0.40, 0.43),
    (-0.31, -0.32),
];

/// 駒を、升の中心 `at` に升の幅 `size` で描く。`flip` なら上下を逆にする(向こう側の駒)。
pub fn draw_man(font: &Font, man: Man, at: Vec2, size: f32, flip: bool) {
    let size = size
        * match man.piece {
            Piece::King | Piece::Rook | Piece::Bishop => 1.0,
            Piece::Gold | Piece::Silver => 0.95,
            Piece::Knight | Piece::Lance => 0.90,
            Piece::Pawn => 0.85,
        };
    let turn = if flip { -1.0 } else { 1.0 };
    let point = |(x, y): (f32, f32)| at + vec2(x, y) * size * turn;
    for i in 1..4 {
        let corner = |n: usize| point(SHAPE[n]);
        draw_triangle(corner(0), corner(i), corner(i + 1), WOOD);
    }
    for i in 0..5 {
        let (a, b) = (point(SHAPE[i]), point(SHAPE[(i + 1) % 5]));
        draw_line(a.x, a.y, b.x, b.y, 1.5, EDGE);
    }
    let color = if man.promoted { RED } else { INK };
    let text = letter(man);
    let font_size = (size * 0.56) as u16;
    // 字の中心は、書き始めの点から右へ幅の半分、上へ高さの半分
    let m = measure_text(text, Some(font), font_size, 1.0);
    let center = vec2(m.width / 2.0, m.height / 2.0 - m.offset_y);
    let start = point((0.0, 0.07)) - center * turn;
    draw_text_ex(
        text,
        start.x,
        start.y,
        TextParams {
            font: Some(font),
            font_size,
            rotation: if flip { std::f32::consts::PI } else { 0.0 },
            color,
            ..Default::default()
        },
    );
}

/// 漢字の文字列を、左下を `at` にして書く。
pub fn draw_kanji(font: &Font, text: &str, at: Vec2, font_size: u16, color: Color) {
    let params = TextParams {
        font: Some(font),
        font_size,
        color,
        ..Default::default()
    };
    draw_text_ex(text, at.x, at.y, params);
}
