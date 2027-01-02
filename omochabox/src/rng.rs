//! A deterministic random number generator (xoshiro256++) to keep in the state of your rules.
//!
//! Rules are pure functions, so they never call an outside source of randomness (the clock, the OS, an external
//! crate). Keep the generator in the game state and update it on every use. Starting from the same seed, the same
//! commands always give the same result, which is what makes reproduction, replay and lockstep play possible.
//!
//! ```
//! use omochabox::Rng;
//!
//! let mut rng = Rng::new(42);
//! let roll = rng.range(1, 6); // 1..=6
//! assert!((1..=6).contains(&roll));
//!
//! let mut deck = [1, 2, 3, 4, 5];
//! rng.shuffle(&mut deck);
//! deck.sort();
//! assert_eq!(deck, [1, 2, 3, 4, 5]);
//!
//! // The same seed gives the same sequence
//! assert_eq!(Rng::new(7).next_u64(), Rng::new(7).next_u64());
//! ```
//!
//! The generator is xoshiro256++ (four `u64` words of state). Seeding expands the seed with SplitMix64, the standard
//! scheme, and yields the same sequence as yomi (`yomi_core::Rng`, and `seed_from_u64` of `rand_xoshiro`). `range`,
//! `below`, `shuffle` and `pick` also map values the way yomi's `random`, `shuffle` and `choose` do (Lemire's method,
//! without bias), so the same seed gives the same values.
//!
//! **The generated sequence never changes between versions**, because expected script logs and saved replays depend
//! on it. This is a different type from `omochabox_runtime::testing::Rng`, which generates the command sequences of
//! invariant tests and is only for tests.

use crate::{__pick as pick, __tr as tr};
use std::fmt;

use crate::wire::{Reader, Wire, WireError, Writer};

/// A deterministic random number generator (xoshiro256++). Keep it as part of the state; `Clone` copies it.
///
/// Any seed works, including 0. `Default` is seed 0 (`Rng::new(0)`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rng([u64; 4]);

impl fmt::Debug for Rng {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d] = self.0;
        write!(f, "Rng([{a:#x}, {b:#x}, {c:#x}, {d:#x}])")
    }
}

impl Default for Rng {
    fn default() -> Self {
        Rng::new(0)
    }
}

/// The i-th output (from 1) of SplitMix64, used only to expand a seed into the state.
/// `const fn` cannot use `&mut` on MSRV 1.75, so the internal value is computed directly from i.
const fn splitmix64(seed: u64, i: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(i));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Rng {
    /// Creates a generator from a seed. The state is the first four outputs of SplitMix64 (the same as yomi and
    /// `seed_from_u64` of `rand_xoshiro`).
    pub const fn new(seed: u64) -> Self {
        let a = splitmix64(seed, 1);
        let b = splitmix64(seed, 2);
        let c = splitmix64(seed, 3);
        let d = splitmix64(seed, 4);
        Rng([a, b, c, d])
    }

    /// Creates a generator from its internal state (the inverse of `state`). Returns `None` for the all-zero state,
    /// which would only ever produce zeros.
    pub const fn from_state(state: [u64; 4]) -> Option<Self> {
        if state[0] == 0 && state[1] == 0 && state[2] == 0 && state[3] == 0 {
            None
        } else {
            Some(Rng(state))
        }
    }

    /// The internal state, for saving and display. Passing it to `from_state` continues the same sequence from here.
    pub const fn state(self) -> [u64; 4] {
        self.0
    }

    /// The next random number (64 bits).
    pub fn next_u64(&mut self) -> u64 {
        let s = &mut self.0;
        let result = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        result
    }

    /// Advances as far as 2^128 calls of `next_u64`.
    ///
    /// Use it to make non-overlapping sequences from one seed: copy the generator and `jump` once for each new
    /// sequence, for example one per player or one per system.
    ///
    /// ```
    /// use omochabox::Rng;
    ///
    /// let world = Rng::new(1);
    /// let mut loot = world;
    /// loot.jump(); // a sequence that does not overlap with world
    /// assert_ne!(world, loot);
    /// ```
    pub fn jump(&mut self) {
        const JUMP: [u64; 4] = [
            0x180E_C6D3_3CFD_0ABA,
            0xD5A6_1266_F0C9_392C,
            0xA958_2618_E03F_C9AA,
            0x39AB_DC45_29B1_661C,
        ];
        let mut acc = [0u64; 4];
        for word in JUMP {
            for bit in 0..64 {
                if word & (1u64 << bit) != 0 {
                    for (a, s) in acc.iter_mut().zip(self.0) {
                        *a ^= s;
                    }
                }
                self.next_u64();
            }
        }
        self.0 = acc;
    }

    /// An integer in `0..span` (`span` is at least 1), mapped without bias by Lemire's method (multiply and reject).
    fn bounded(&mut self, span: u64) -> u64 {
        let mut m = u128::from(self.next_u64()) * u128::from(span);
        let mut low = m as u64;
        if low < span {
            let threshold = span.wrapping_neg() % span;
            while low < threshold {
                m = u128::from(self.next_u64()) * u128::from(span);
                low = m as u64;
            }
        }
        (m >> 64) as u64
    }

    /// An integer in `0..n` (`n` is at least 1), without bias. Same value and same consumption as `range(0, n - 1)`.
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
        self.bounded(n)
    }

    /// An index in `0..len` (`len` is at least 1).
    ///
    /// # Panics
    ///
    /// If `len` is 0.
    pub fn index(&mut self, len: usize) -> usize {
        self.below(len as u64) as usize
    }

    /// An integer in `lo..=hi` (`lo <= hi`). Same value and same consumption as yomi's `random(lo, hi)`.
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
        let span = (hi as u64).wrapping_sub(lo as u64).wrapping_add(1);
        if span == 0 {
            return self.next_u64() as i64; // i64 の全域(yomi と同じく、64bit をそのまま読み替える)
        }
        lo.wrapping_add(self.bounded(span) as i64)
    }

    /// True with probability `num / den` (`den` is at least 1).
    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.below(den) < num
    }

    /// True with a chance of `p` percent (0 to 100). Same as `chance(p, 100)`.
    pub fn percent(&mut self, p: u64) -> bool {
        self.chance(p, 100)
    }

    /// Picks one item from a list, which must not be empty.
    pub fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.index(items.len())].clone()
    }

    /// Shuffles the items (Fisher–Yates: from the back, swaps each with `index(i + 1)`, like yomi's `shuffle`).
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.index(i + 1);
            items.swap(i, j);
        }
    }
}

impl Wire for Rng {
    fn encode(&self, w: &mut Writer) {
        self.0.encode(w);
    }
    fn decode(r: &mut Reader) -> Result<Self, WireError> {
        let state = <[u64; 4]>::decode(r)?;
        Rng::from_state(state).ok_or(WireError::BadWord {
            what: pick!(
                "random generator state (all zeros is not allowed)",
                "乱数の状態(すべて 0 は不可)"
            ),
            word: "0 0 0 0".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 同じシードからは同じ列になる() {
        let mut a = Rng::new(123);
        let mut b = Rng::new(123);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn 列は版をまたいで変えない() {
        // xoshiro256++ の参照値(シード 0 から。yomi-core 0.4 の固定値と同じ)。変わったら期待ログ・リプレイが壊れる
        let mut rng = Rng::new(0);
        assert_eq!(rng.next_u64(), 0x5317_5D61_490B_23DF);
        assert_eq!(rng.next_u64(), 0x61DA_6F3D_C380_D507);
        assert_eq!(rng.next_u64(), 0x5C0F_DF91_EC9A_7BFC);
    }

    #[test]
    fn 参照実装の列と同じ() {
        // xoshiro256++ の参照実装(rand_xoshiro の reference テスト)の状態 [1, 2, 3, 4] からの列
        let mut rng = Rng::from_state([1, 2, 3, 4]).unwrap();
        let expected = [
            41943041,
            58720359,
            3588806011781223,
            3591011842654386,
            9228616714210784205,
            9973669472204895162,
            14011001112246962877,
            12406186145184390807,
            15849039046786891736,
            10450023813501588000,
        ];
        for e in expected {
            assert_eq!(rng.next_u64(), e);
        }
    }

    #[test]
    fn すべて0の状態は作れない() {
        assert_eq!(Rng::from_state([0; 4]), None);
        assert_ne!(Rng::new(0).state(), [0; 4]);
        assert_eq!(Rng::default(), Rng::new(0));
    }

    #[test]
    fn jump_した列は元の列と重ならない() {
        let a = Rng::new(3);
        let mut b = a;
        b.jump();
        assert_ne!(a, b);
        let mut a2 = a;
        let xs: Vec<u64> = (0..16).map(|_| a2.next_u64()).collect();
        let ys: Vec<u64> = (0..16).map(|_| b.next_u64()).collect();
        assert!(xs.iter().all(|x| !ys.contains(x)));
        // 参照実装(rand_xoshiro の jump)の値
        let mut r = Rng::from_state([1, 2, 3, 4]).unwrap();
        r.jump();
        assert_eq!(
            r.state(),
            [
                0x8C7A_1539_56B5_F3D1,
                0x701F_1A71_3401_D85E,
                0x6527_F66A_6546_9085,
                0x8386_B786_C440_8050,
            ]
        );
    }

    #[test]
    fn below_は偏りなく写す() {
        // Lemire の方式: below(n) と range(0, n - 1) は同じ値・同じ消費
        let mut a = Rng::new(11);
        let mut b = Rng::new(11);
        for n in 1..200u64 {
            assert_eq!(a.below(n) as i64, b.range(0, n as i64 - 1));
        }
        assert_eq!(a, b);
    }

    #[test]
    fn 範囲の両端を含む() {
        let mut rng = Rng::new(1);
        let mut seen = [false; 3];
        for _ in 0..200 {
            let v = rng.range(-1, 1);
            seen[(v + 1) as usize] = true;
        }
        assert_eq!(seen, [true; 3]);
        assert_eq!(Rng::new(5).range(i64::MIN, i64::MAX), {
            let mut r = Rng::new(5);
            r.next_u64() as i64
        });
    }

    #[test]
    fn かき混ぜても要素は変わらない() {
        let mut rng = Rng::new(9);
        let mut items: Vec<u32> = (0..20).collect();
        rng.shuffle(&mut items);
        assert_ne!(items, (0..20).collect::<Vec<_>>());
        items.sort();
        assert_eq!(items, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn 一行に書き出して読み戻せる() {
        let mut rng = Rng::new(77);
        rng.next_u64();
        let line = rng.to_line();
        let mut back = Rng::from_line(&line).unwrap();
        assert_eq!(back, rng);
        assert_eq!(back.next_u64(), rng.next_u64());
    }
}
