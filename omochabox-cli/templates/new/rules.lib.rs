//! {{name}} のルール。純粋関数だけを書く(描画・入力・音・時刻・runtime を使わない)。
//!
//! 足場は `cargo omochabox pattern apply <id> --name <名前>` で足せる(下の目印の前に `pub mod` が足される)。
#![deny(clippy::float_arithmetic)]

{{modules_mark}}
