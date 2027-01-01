//! 爆弾の文言。見本(`examples/tips/minimal`)では `main.rs` の中にあって外から使えないので、同じものを書く
//! (README の「5分で試す」と同じ文言)。`playground/rules` もこのファイルを使う。

use bomb::{Bomb, Event};
use omochabox_runtime::Narrate;

/// 爆弾の表示。
pub struct BombText;

impl Narrate for BombText {
    type Rules = bomb::rules::Rules;
    const STEP: &'static str = "t";

    fn event(event: &Event) -> String {
        match event {
            Event::Lit { fuse } => format!("火がついた(あと{fuse})"),
            Event::Burning { left } => format!("じりじり…あと{left}"),
            Event::Exploded => "ドカン!".to_string(),
            Event::Ignored => "何も起きない".to_string(),
        }
    }

    fn state(state: &Bomb) -> Vec<String> {
        vec![format!("{state:?}")]
    }
}
