use bomb::{Bomb, Event};
use omochabox_runtime::{cli, Narrate};

/// 表示(日本語の文言)はルールの外に書く。
struct BombText;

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

fn main() -> std::process::ExitCode {
    cli::main(&[cli::Entry::new::<BombText>("bomb")])
}
