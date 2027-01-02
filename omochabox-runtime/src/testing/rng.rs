//! A random generator for the sequences of tests.

use omochabox::__tr as tr;

/// A random generator with a fixed seed (xorshift64), used only to make the sequences of tests.
/// For randomness in the state of your rules, use `omochabox::Rng`, whose sequence does not change between versions.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// Creates a generator from a seed, mixing it so that nearby seeds give unrelated sequences.
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// Returns the next random number (64 bits). The same seed gives the same sequence
    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// An integer in `0..n` (n is at least 1).
    ///
    /// # Panics
    ///
    /// If `n` is 0.
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(
            n > 0,
            "{}",
            tr!("below(0) is not allowed", "below(0) は使えません")
        );
        self.next_u64() % n
    }

    /// An index in `0..len`.
    pub fn index(&mut self, len: usize) -> usize {
        self.below(len as u64) as usize
    }

    /// An integer in `lo..=hi`.
    ///
    /// # Panics
    ///
    /// If `lo > hi`.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        assert!(
            lo <= hi,
            "{}",
            tr!("range({lo}, {hi}) is empty", "range({lo}, {hi}) は空です")
        );
        lo + self.below((hi - lo + 1) as u64) as i64
    }

    /// True with probability `num / den`.
    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.below(den) < num
    }

    /// True with a chance of `p` percent (0 to 100). Same as `chance(p, 100)`, to match `omochabox::Rng`.
    pub fn percent(&mut self, p: u64) -> bool {
        self.chance(p, 100)
    }

    /// Picks one item from a list, which must not be empty.
    pub fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.index(items.len())].clone()
    }

    /// Shuffles the items (Fisher–Yates, by the same procedure as `omochabox::Rng::shuffle`).
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.index(i + 1);
            items.swap(i, j);
        }
    }
}
