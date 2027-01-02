//! 駒の絵。既定のフォントに駒の文字がないので、円・四角・凸の多角形を重ねて描く。
//! 座標は升の中心を原点、升の幅を1とする(下が正)。

use game_boardgame_chess::chess::{Man, Piece, Side};
use macroquad::prelude::*;

enum Shape {
    /// 中心と半径
    Dot(f32, f32, f32),
    /// 左上と右下
    Bar(f32, f32, f32, f32),
    /// 凸の多角形
    Poly(&'static [(f32, f32)]),
}

use Shape::{Bar, Dot, Poly};

const PAWN: &[Shape] = &[
    Dot(0.0, -0.15, 0.13),
    Poly(&[(-0.07, -0.05), (0.07, -0.05), (0.17, 0.28), (-0.17, 0.28)]),
    Bar(-0.22, 0.26, 0.22, 0.37),
];
const KNIGHT: &[Shape] = &[
    Poly(&[
        (0.00, -0.34),
        (0.14, -0.26),
        (0.23, -0.06),
        (0.25, 0.28),
        (-0.17, 0.28),
        (-0.08, 0.08),
    ]),
    Poly(&[
        (0.02, -0.34),
        (-0.12, -0.22),
        (-0.29, 0.00),
        (-0.26, 0.09),
        (-0.18, 0.11),
        (0.06, -0.02),
    ]),
    Poly(&[(-0.04, -0.28), (0.02, -0.43), (0.10, -0.28)]),
    Bar(-0.24, 0.26, 0.28, 0.37),
];
const BISHOP: &[Shape] = &[
    Dot(0.0, -0.36, 0.05),
    Poly(&[
        (0.0, -0.33),
        (0.12, -0.18),
        (0.15, -0.04),
        (0.08, 0.10),
        (-0.08, 0.10),
        (-0.15, -0.04),
        (-0.12, -0.18),
    ]),
    Bar(-0.13, 0.08, 0.13, 0.14),
    Poly(&[(-0.07, 0.13), (0.07, 0.13), (0.17, 0.28), (-0.17, 0.28)]),
    Bar(-0.25, 0.26, 0.25, 0.37),
];
const ROOK: &[Shape] = &[
    Bar(-0.24, -0.34, -0.13, -0.18),
    Bar(-0.055, -0.34, 0.055, -0.18),
    Bar(0.13, -0.34, 0.24, -0.18),
    Bar(-0.24, -0.23, 0.24, -0.12),
    Poly(&[(-0.15, -0.12), (0.15, -0.12), (0.18, 0.28), (-0.18, 0.28)]),
    Bar(-0.26, 0.26, 0.26, 0.37),
];
const QUEEN: &[Shape] = &[
    Dot(-0.32, -0.20, 0.045),
    Dot(-0.17, -0.31, 0.045),
    Dot(0.0, -0.35, 0.045),
    Dot(0.17, -0.31, 0.045),
    Dot(0.32, -0.20, 0.045),
    Poly(&[(-0.32, -0.20), (-0.11, 0.06), (-0.20, 0.14)]),
    Poly(&[(-0.17, -0.31), (-0.02, 0.06), (-0.18, 0.12)]),
    Poly(&[(0.0, -0.35), (0.08, 0.10), (-0.08, 0.10)]),
    Poly(&[(0.17, -0.31), (0.18, 0.12), (0.02, 0.06)]),
    Poly(&[(0.32, -0.20), (0.20, 0.14), (0.11, 0.06)]),
    Poly(&[(-0.21, 0.04), (0.21, 0.04), (0.16, 0.28), (-0.16, 0.28)]),
    Bar(-0.25, 0.26, 0.25, 0.37),
];
const KING: &[Shape] = &[
    Bar(-0.03, -0.43, 0.03, -0.14),
    Bar(-0.09, -0.37, 0.09, -0.31),
    Dot(-0.15, -0.04, 0.13),
    Dot(0.15, -0.04, 0.13),
    Poly(&[(0.0, -0.20), (0.10, -0.06), (0.0, 0.10), (-0.10, -0.06)]),
    Poly(&[(-0.26, 0.02), (0.26, 0.02), (0.17, 0.28), (-0.17, 0.28)]),
    Bar(-0.25, 0.26, 0.25, 0.37),
];

fn shapes(piece: Piece) -> &'static [Shape] {
    match piece {
        Piece::Pawn => PAWN,
        Piece::Knight => KNIGHT,
        Piece::Bishop => BISHOP,
        Piece::Rook => ROOK,
        Piece::Queen => QUEEN,
        Piece::King => KING,
    }
}

fn fill(shapes: &[Shape], at: Vec2, size: f32, color: Color) {
    let point = |(x, y): (f32, f32)| at + vec2(x, y) * size;
    for shape in shapes {
        match *shape {
            Dot(x, y, r) => {
                let p = point((x, y));
                draw_circle(p.x, p.y, r * size, color);
            }
            Bar(x0, y0, x1, y1) => {
                let (a, b) = (point((x0, y0)), point((x1, y1)));
                draw_rectangle(a.x, a.y, b.x - a.x, b.y - a.y, color);
            }
            Poly(points) => {
                for pair in points[1..].windows(2) {
                    draw_triangle(point(points[0]), point(pair[0]), point(pair[1]), color);
                }
            }
        }
    }
}

/// 駒を、升の中心 `at` に升の幅 `size` で描く。縁は、少しずらした絵を下に重ねて作る。
pub fn draw_man(man: Man, at: Vec2, size: f32) {
    let light = Color::new(0.97, 0.96, 0.92, 1.0);
    let dark = Color::new(0.13, 0.14, 0.17, 1.0);
    let (body, edge) = match man.side {
        Side::White => (light, dark),
        Side::Black => (dark, Color::new(0.78, 0.78, 0.76, 1.0)),
    };
    let shapes = shapes(man.piece);
    let width = size * 0.025;
    for (dx, dy) in [
        (1.0, 0.0),
        (0.7, 0.7),
        (0.0, 1.0),
        (-0.7, 0.7),
        (-1.0, 0.0),
        (-0.7, -0.7),
        (0.0, -1.0),
        (0.7, -0.7),
    ] {
        fill(shapes, at + vec2(dx, dy) * width, size, edge);
    }
    fill(shapes, at, size, body);
    if man.piece == Piece::Knight {
        let eye = at + vec2(-0.07, -0.17) * size;
        draw_circle(eye.x, eye.y, size * 0.025, edge);
    }
}
