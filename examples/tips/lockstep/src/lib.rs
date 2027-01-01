//! lockstep: 通信で同期する、いちばん小さな形(ロックステップ)。
//!
//! 全員が同じコマンド列を同じ順で適用すれば、全員が同じ状態になる(ルールが決定論だから)。
//! だから送るのは状態ではなく**コマンド**だけ。全員が「このティックの分は出し終えた」と伝え、
//! 揃うまで進まない。進めたあとの状態ハッシュを交換して、ずれを検出する。
//!
//! 含めないもの: 欠落の再送・認証・遅延補償(入力遅延・巻き戻し)・実際のソケット(`Transport` を自分で実装する)。
//! ここでは同一プロセス内の `Loopback` で確かめる。

use omochabox::wire::{Reader, Wire, WireError, Writer};

/// 綱の位置の限界(これを超えたら勝負あり。範囲を決めておくと整数があふれない)。
pub const LIMIT: i32 = 1000;

/// 綱引きの綱。位置が正なら右が優勢。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rope {
    /// 綱の位置
    pub pos: i32,
}

// 途中参加で写しを送るために、状態を1行の文字列にできるようにする。
impl Wire for Rope {
    fn encode(&self, w: &mut Writer) {
        self.pos.encode(w);
    }

    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        Ok(Rope {
            pos: i32::decode(r)?,
        })
    }
}

/// 起きたこと。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// 引いた
    Pulled { by: i32 },
    /// 勢いで倍になった
    Doubled,
    /// 摩擦で中央に戻った
    Eased,
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Rope, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 引く(右が正)。
    #[rule(command)]
    pub fn pull(state: Rope, by: i32) -> Outcome {
        Outcome::only_event(
            Rope {
                pos: state.pos + by,
            },
            Event::Pulled { by },
        )
    }

    /// 勢いで倍にする。「引く」と順序を入れ替えると結果が変わる(順序が揃っていないと、人ごとに状態が分かれる)。
    #[rule(command)]
    pub fn surge(state: Rope) -> Outcome {
        let pos = (state.pos * 2).clamp(-LIMIT, LIMIT);
        Outcome::only_event(Rope { pos }, Event::Doubled)
    }

    /// 毎ステップ、摩擦で中央に1戻る。
    #[rule(on_step, order = 1)]
    pub fn friction(state: Rope) -> Outcome {
        match state.pos.signum() {
            0 => Outcome::unchanged(state),
            s => Outcome::only_event(Rope { pos: state.pos - s }, Event::Eased),
        }
    }
}
