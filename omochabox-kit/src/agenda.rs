//! An agenda: what happens at which turn or tick, kept in order of time.
//!
//! Keep things like a torch burning out, a wound healing or a delayed event by the time they happen, instead of
//! counting every one of them down each turn. Entries at the same time are ordered by their kind `K` (`Ord`), so
//! the processing order is deterministic.

/// One entry. Entries are ordered by `(due, kind)`, ascending.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Entry<T, K> {
    /// When it happens
    pub due: T,
    /// What happens
    pub kind: K,
}

/// An agenda. It keeps entries in ascending order of `(due, kind)`; the same entry can be added more than once.
///
/// ```
/// use omochabox_kit::Agenda;
///
/// let mut a = Agenda::new();
/// a.schedule(5, "burn_out");
/// a.schedule(3, "warn");
/// a.schedule(3, "heal");
/// // Take the entries due by time 3, in order of time and kind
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
    /// An empty agenda.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts an entry at its place in the order.
    pub fn schedule(&mut self, due: T, kind: K) {
        let e = Entry { due, kind };
        let at = self.entries.partition_point(|x| *x <= e);
        self.entries.insert(at, e);
    }

    /// Removes the entries that match a condition (for example, when a light is put out, the entries for that light).
    pub fn cancel(&mut self, mut f: impl FnMut(&K) -> bool) {
        self.entries.retain(|e| !f(&e.kind));
    }

    /// Removes and returns the entries due by `now`, in order.
    pub fn take_due(&mut self, now: T) -> std::vec::Drain<'_, Entry<T, K>> {
        let n = self.entries.partition_point(|e| e.due <= now);
        self.entries.drain(..n)
    }

    /// The time of the next entry (None if empty).
    pub fn next_due(&self) -> Option<T> {
        self.entries.first().map(|e| e.due)
    }

    /// The entries, in order.
    pub fn iter(&self) -> std::slice::Iter<'_, Entry<T, K>> {
        self.entries.iter()
    }

    /// The entries, in order, as a slice.
    pub fn as_slice(&self) -> &[Entry<T, K>] {
        &self.entries
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Removes every entry.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Whether the entries are in ascending order of `(due, kind)` (for checking invariants; always true if you only
    /// use the operations of this type).
    pub fn is_sorted(&self) -> bool {
        self.entries.windows(2).all(|w| w[0] <= w[1])
    }

    /// Maps every time with `f`, keeping the order (for example, to compare states with times made relative).
    /// `f` must preserve order, that is, be monotonically increasing.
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
