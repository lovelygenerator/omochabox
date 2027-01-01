//! ルールの状態に持たせる、決定論の乱数(xoshiro256++)。
//!
//! ルールは純粋関数なので、外の乱数(時刻・OS・外部クレート)を呼ばない。乱数の内部状態を
//! ゲームの状態に入れ、使うたびに更新する。同じシードから始めれば、同じコマンド列で必ず同じ結果になる
//! (再現・リプレイ・同期対戦のため)。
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
//! // 同じシードからは同じ列になる
//! assert_eq!(Rng::new(7).next_u64(), Rng::new(7).next_u64());
//! ```
//!
//! 生成器は xoshiro256++(状態は `u64` 4つ)。シードからの初期化は SplitMix64 で状態を展開する標準の方式で、
//! yomi(`yomi_core::Rng`、`rand_xoshiro` の `seed_from_u64`)と同じ列を出す。`range`・`below`・`shuffle`・`pick` も
//! yomi の `random`・`shuffle`・`choose` と同じ写し方(Lemire の方式。偏りがない)なので、同じシードから同じ値になる。
//!
//! **生成する値の列は版をまたいでも変えない**(台本の期待ログ・保存したリプレイが乱数の列に依存するため。
//! 0.1 の前に SplitMix64 から xoshiro256++ へ一度だけ変えた。12-08 の決定)。
//! 不変条件テストの操作列を作る `omochabox_runtime::testing::Rng` とは別物(あちらはテスト専用)。

use std::fmt;

use crate::wire::{Reader, Wire, WireError, Writer};

/// 決定論の乱数(xoshiro256++)。状態の一部として持ち、`Clone` で複製できる。
///
/// どのシード(0 を含む)からでも使える。`Default` はシード 0(`Rng::new(0)`)。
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

/// SplitMix64 の i 番目(1 から)の出力(シードから状態を展開するときだけ使う)。
/// MSRV 1.75 の `const fn` で `&mut` を使えないので、内部の値を i から直接作る。
const fn splitmix64(seed: u64, i: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(i));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Rng {
    /// シードから作る。状態は SplitMix64 の最初の4つの出力(yomi・`rand_xoshiro` の `seed_from_u64` と同じ)。
    pub const fn new(seed: u64) -> Self {
        let a = splitmix64(seed, 1);
        let b = splitmix64(seed, 2);
        let c = splitmix64(seed, 3);
        let d = splitmix64(seed, 4);
        Rng([a, b, c, d])
    }

    /// 内部状態から作る(`state` の逆)。すべて 0 の状態は列がすべて 0 になるので `None`。
    pub const fn from_state(state: [u64; 4]) -> Option<Self> {
        if state[0] == 0 && state[1] == 0 && state[2] == 0 && state[3] == 0 {
            None
        } else {
            Some(Rng(state))
        }
    }

    /// 内部状態(`from_state` に渡すと、ここから同じ列が続く)。保存・表示用。
    pub const fn state(self) -> [u64; 4] {
        self.0
    }

    /// 次の乱数(64bit)。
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

    /// 2^128 回 `next_u64` を呼んだのと同じだけ進める。
    ///
    /// 1つのシードから、互いに重ならない乱数列を作るのに使う(複製して `jump` するたびに別の列。
    /// プレイヤー別・システム別に乱数を分けるとき)。
    ///
    /// ```
    /// use omochabox::Rng;
    ///
    /// let world = Rng::new(1);
    /// let mut loot = world;
    /// loot.jump(); // world とは重ならない列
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

    /// `0..span` の整数(`span` は 1 以上)。Lemire の方式(掛け算と棄却)で偏りなく写す。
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

    /// `0..n`(`n` は 1 以上)。偏りなく写す(`range(0, n - 1)` と同じ値・同じ消費)。
    ///
    /// # Panics
    ///
    /// `n` が 0 のとき。
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "below(0) は使えません");
        self.bounded(n)
    }

    /// `0..len` の添字(`len` は 1 以上)。
    ///
    /// # Panics
    ///
    /// `len` が 0 のとき。
    pub fn index(&mut self, len: usize) -> usize {
        self.below(len as u64) as usize
    }

    /// `lo..=hi` の整数(`lo <= hi`)。yomi の `random(lo, hi)` と同じ値・同じ消費。
    ///
    /// # Panics
    ///
    /// `lo > hi` のとき。
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        assert!(lo <= hi, "range({lo}, {hi}) は空です");
        let span = (hi as u64).wrapping_sub(lo as u64).wrapping_add(1);
        if span == 0 {
            return self.next_u64() as i64; // i64 の全域(yomi と同じく、64bit をそのまま読み替える)
        }
        lo.wrapping_add(self.bounded(span) as i64)
    }

    /// 確率 `num / den` で true(`den` は 1 以上)。
    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.below(den) < num
    }

    /// `p` パーセント(0〜100)で true。`chance(p, 100)` と同じ。
    pub fn percent(&mut self, p: u64) -> bool {
        self.chance(p, 100)
    }

    /// 一覧から1つ選ぶ(空でないこと)。
    pub fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.index(items.len())].clone()
    }

    /// 並びをかき混ぜる(Fisher–Yates。後ろから順に `index(i + 1)` と入れ替える。yomi の `shuffle` と同じ)。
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
            what: "乱数の状態(すべて 0 は不可)",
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
