//! Random streams, one per purpose.
//!
//! If one generator is shared between purposes (the map, the deck, enemies, rewards and so on), drawing a different
//! number of times for one of them changes the results of all the others. With a stream per purpose, you can tune
//! rewards without changing the map, and a lookahead bot can replace just one stream.

use omochabox::Rng;

/// Makes `N` non-overlapping random streams from a seed. Stream 0 is `Rng::new(seed)`, and stream `i` is that
/// generator after `i` calls of [`Rng::jump`]. The streams are 2^128 values apart, so they do not overlap.
///
/// The order of the streams does not change between versions, because a different order would make a different game
/// from the same seed. When you add a purpose, add it at the end.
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
