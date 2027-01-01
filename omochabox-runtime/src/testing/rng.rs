//! テストの操作列用の乱数。

/// 固定シードの乱数(xorshift64)。テストの操作列を作るためだけに使う。
/// ルールの状態に持たせる乱数は `omochabox::Rng`(列が版をまたいで変わらない)。
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// シードから作る。近いシードでも列がばらけるように混ぜる。
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// 次の乱数(64bit)を返す。同じシードなら同じ列になる
    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// `0..n`(n は 1 以上)。
    ///
    /// # Panics
    ///
    /// `n` が 0 のとき。
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "below(0) は使えません");
        self.next_u64() % n
    }

    /// `0..len` の添字。
    pub fn index(&mut self, len: usize) -> usize {
        self.below(len as u64) as usize
    }

    /// `lo..=hi` の整数。
    ///
    /// # Panics
    ///
    /// `lo > hi` のとき。
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        assert!(lo <= hi, "range({lo}, {hi}) は空です");
        lo + self.below((hi - lo + 1) as u64) as i64
    }

    /// 確率 `num / den` で true。
    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.below(den) < num
    }

    /// `p` パーセント(0〜100)で true。`chance(p, 100)` と同じ(`omochabox::Rng` とそろえた)。
    pub fn percent(&mut self, p: u64) -> bool {
        self.chance(p, 100)
    }

    /// 一覧から1つ選ぶ(空でないこと)。
    pub fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.index(items.len())].clone()
    }

    /// 並びをかき混ぜる(Fisher–Yates。`omochabox::Rng::shuffle` と同じ手順)。
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.index(i + 1);
            items.swap(i, j);
        }
    }
}
