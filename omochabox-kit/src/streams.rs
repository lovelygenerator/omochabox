//! 用途ごとの乱数の流れ。
//!
//! 1つの乱数を用途(地図・山札・敵・報酬など)で共有すると、ある用途で引く回数が変わっただけで
//! ほかの用途の結果まで変わる。用途ごとに流れを分けておけば、地図を変えずに報酬の調整ができ、
//! 先読みの遊び手が1つの流れだけを差し替えることもできる。

use omochabox::Rng;

/// シードから `N` 本の重ならない乱数の流れを作る。0 本目は `Rng::new(seed)`、`i` 本目は
/// それを `i` 回 [`Rng::jump`] したもの(各流れは 2^128 個ずつ離れていて重ならない)。
///
/// 流れの並びは版をまたいで変えない(並びを変えると同じシードで別のゲームになる)。
/// 用途を足すときは末尾に足す。
///
/// ```
/// use omochabox::Rng;
///
/// let [map, mut shuffle] = omochabox_kit::streams::split::<2>(7);
/// assert_eq!(map, Rng::new(7));
/// let mut expected = Rng::new(7);
/// expected.jump();
/// assert_eq!(shuffle.next_u64(), expected.next_u64());
/// ```
pub fn split<const N: usize>(seed: u64) -> [Rng; N] {
    let mut next = Rng::new(seed);
    core::array::from_fn(|_| {
        let this = next;
        next.jump();
        this
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 流れの_i_本目は_i_回_jump_したもの() {
        let s = split::<4>(42);
        let mut r = Rng::new(42);
        for stream in s {
            assert_eq!(stream, r);
            r.jump();
        }
    }

    #[test]
    fn 本数を増やしても前の流れは変わらない() {
        let two = split::<2>(9);
        let three = split::<3>(9);
        assert_eq!(two[..], three[..2]);
    }
}
