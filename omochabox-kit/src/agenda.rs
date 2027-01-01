//! 予定表: 「何手目(何ティック目)に何が起きるか」を時刻の順に持つ。
//!
//! 明かりの燃え尽き・傷の回復・遅れて届く出来事などを、毎手すべての予定を数え下げる代わりに
//! 起きる時刻で持つ。同じ時刻の予定は種類 `K` の順(`Ord`)に並ぶので、処理の順は決定的になる。

/// 予定1つ。並びは `(due, kind)` の昇順。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Entry<T, K> {
    /// 起きる時刻
    pub due: T,
    /// 種類
    pub kind: K,
}

/// 予定表。予定を `(due, kind)` の昇順で持つ(同じ予定は何度でも入れられる)。
///
/// ```
/// use omochabox_kit::Agenda;
///
/// let mut a = Agenda::new();
/// a.schedule(5, "burn_out");
/// a.schedule(3, "warn");
/// a.schedule(3, "heal");
/// // 時刻 3 までに起きる予定を、時刻と種類の順に取り出す
/// let now: Vec<_> = a.take_due(3).map(|e| e.kind).collect();
/// assert_eq!(now, ["heal", "warn"]);
/// assert_eq!(a.next_due(), Some(5));
/// ```
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Agenda<T, K> {
    entries: Vec<Entry<T, K>>,
}

impl<T, K> Default for Agenda<T, K> {
    fn default() -> Self {
        Agenda {
            entries: Vec::new(),
        }
    }
}

impl<T: Ord + Copy, K: Ord> Agenda<T, K> {
    /// 空の予定表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 予定を並びの位置に入れる。
    pub fn schedule(&mut self, due: T, kind: K) {
        let e = Entry { due, kind };
        let at = self.entries.partition_point(|x| *x <= e);
        self.entries.insert(at, e);
    }

    /// 条件に当たる予定を取り除く(明かりを消したらその明かりの予定を消す、など)。
    pub fn cancel(&mut self, mut f: impl FnMut(&K) -> bool) {
        self.entries.retain(|e| !f(&e.kind));
    }

    /// 時刻 `now` までに起きる予定を、並びの順に取り除いて返す。
    pub fn take_due(&mut self, now: T) -> std::vec::Drain<'_, Entry<T, K>> {
        let n = self.entries.partition_point(|e| e.due <= now);
        self.entries.drain(..n)
    }

    /// 次に起きる予定の時刻(空なら None)。
    pub fn next_due(&self) -> Option<T> {
        self.entries.first().map(|e| e.due)
    }

    /// 予定(並びの順)。
    pub fn iter(&self) -> std::slice::Iter<'_, Entry<T, K>> {
        self.entries.iter()
    }

    /// 予定(並びの順)を1列で。
    pub fn as_slice(&self) -> &[Entry<T, K>] {
        &self.entries
    }

    /// 予定の数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 予定がないか。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// すべての予定を取り除く。
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// 並びが `(due, kind)` の昇順か(不変条件の確認用。この型の操作だけなら常に真)。
    pub fn is_sorted(&self) -> bool {
        self.entries.windows(2).all(|w| w[0] <= w[1])
    }

    /// すべての時刻を `f` で写す(並びは保つ)。時刻を相対に直して状態を比べるときなど。
    /// `f` は順を保つ(単調増加の)関数にすること。
    pub fn map_due(&mut self, mut f: impl FnMut(T) -> T) {
        for e in &mut self.entries {
            e.due = f(e.due);
        }
    }
}

impl<T: Ord + Copy, K: Ord> FromIterator<(T, K)> for Agenda<T, K> {
    fn from_iter<I: IntoIterator<Item = (T, K)>>(iter: I) -> Self {
        let mut a = Agenda::new();
        for (due, kind) in iter {
            a.schedule(due, kind);
        }
        a
    }
}

impl<'a, T, K> IntoIterator for &'a Agenda<T, K> {
    type Item = &'a Entry<T, K>;
    type IntoIter = std::slice::Iter<'a, Entry<T, K>>;
    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 同じ時刻の予定は種類の順で_入れた順によらない() {
        let a: Agenda<u32, u8> = [(2, 3), (1, 9), (2, 1), (2, 2)].into_iter().collect();
        let b: Agenda<u32, u8> = [(2, 2), (2, 1), (1, 9), (2, 3)].into_iter().collect();
        assert_eq!(a, b);
        let v: Vec<(u32, u8)> = a.iter().map(|e| (e.due, e.kind)).collect();
        assert_eq!(v, [(1, 9), (2, 1), (2, 2), (2, 3)]);
        assert!(a.is_sorted());
    }

    #[test]
    fn take_due_は時刻までの予定だけを取り除く() {
        let mut a: Agenda<u32, u8> = [(1, 0), (3, 0), (5, 0)].into_iter().collect();
        assert_eq!(a.take_due(3).count(), 2);
        assert_eq!(a.len(), 1);
        assert_eq!(a.next_due(), Some(5));
        assert_eq!(a.take_due(4).count(), 0);
    }

    #[test]
    fn cancel_は条件に当たる予定を消す() {
        let mut a: Agenda<u32, u8> = [(1, 1), (2, 2), (3, 1)].into_iter().collect();
        a.cancel(|k| *k == 1);
        assert_eq!(a.len(), 1);
        a.clear();
        assert!(a.is_empty());
    }
}
