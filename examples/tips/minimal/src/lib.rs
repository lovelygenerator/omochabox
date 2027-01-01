/// 爆弾の状態。導火線の残りステップ数(None = 火がついていない)。
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bomb {
    pub fuse: Option<u32>,
    pub exploded: bool,
}

/// 起きたこと。表示や効果音の判断は含めない。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Lit { fuse: u32 },
    Burning { left: u32 },
    Exploded,
    Ignored,
}

pub type Outcome = omochabox::Outcome<Bomb, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 導火線に火をつける(コマンド)。
    #[rule(command)]
    pub fn light(state: Bomb, fuse: u32) -> Outcome {
        if state.exploded || state.fuse.is_some() || fuse == 0 {
            return Outcome::only_event(state, Event::Ignored);
        }
        Outcome::only_event(
            Bomb {
                fuse: Some(fuse),
                ..state
            },
            Event::Lit { fuse },
        )
    }

    /// 毎ステップ、導火線が1つ燃える。
    #[rule(on_step, order = 1)]
    pub fn burn(state: Bomb) -> Outcome {
        match state.fuse {
            Some(1) => Outcome::only_event(
                Bomb {
                    fuse: None,
                    exploded: true,
                },
                Event::Exploded,
            ),
            Some(n) => Outcome::only_event(
                Bomb {
                    fuse: Some(n - 1),
                    ..state
                },
                Event::Burning { left: n - 1 },
            ),
            None => Outcome::unchanged(state),
        }
    }
}
