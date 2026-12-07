//! Memo cells (architecture, section 12.1; TOOL1).

use std::sync::{Arc, Mutex, PoisonError};

/// One cached output of a step, with the value of the inputs that it was made from (TOOL1).
pub struct Memo<K, V> {
    cell: Mutex<Option<(K, Arc<V>)>>,
}

impl<K, V> Default for Memo<K, V> {
    fn default() -> Self {
        Memo {
            cell: Mutex::new(None),
        }
    }
}

impl<K: PartialEq + Clone, V> Memo<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the cached value when its key equals `key`; else makes it, keeps it and returns it.
    /// The lock is held while `make` runs, so two threads never make the same value.
    pub fn get(&self, key: &K, make: impl FnOnce() -> V) -> Arc<V> {
        let mut cell = self.cell.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((cached, value)) = cell.as_ref()
            && cached == key
        {
            return value.clone();
        }
        let value = Arc::new(make());
        *cell = Some((key.clone(), value.clone()));
        value
    }
}

/// A `Memo` with up to `MEMO_SET_LEN` keys; a new key replaces the oldest.
pub struct MemoSet<K, V> {
    cells: Mutex<Vec<(K, Arc<V>)>>,
}

pub const MEMO_SET_LEN: usize = 8;

impl<K, V> Default for MemoSet<K, V> {
    fn default() -> Self {
        MemoSet {
            cells: Mutex::new(Vec::new()),
        }
    }
}

impl<K: PartialEq + Clone, V> MemoSet<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    /// As `Memo::get`, for up to `MEMO_SET_LEN` keys.
    pub fn get(&self, key: &K, make: impl FnOnce() -> V) -> Arc<V> {
        let mut cells = self.cells.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, value)) = cells.iter().find(|(cached, _)| cached == key) {
            return value.clone();
        }
        let value = Arc::new(make());
        if cells.len() == MEMO_SET_LEN {
            cells.remove(0);
        }
        cells.push((key.clone(), value.clone()));
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_memo_makes_a_value_again_only_for_a_new_key() {
        let memo = Memo::new();
        let first = memo.get(&1, || "one".to_string());
        assert!(Arc::ptr_eq(
            &first,
            &memo.get(&1, || unreachable!("the key is cached"))
        ));
        assert_eq!(*memo.get(&2, || "two".to_string()), "two");
        assert_eq!(*memo.get(&1, || "one again".to_string()), "one again");
    }

    #[test]
    fn a_memo_set_replaces_its_oldest_key() {
        let set = MemoSet::new();
        for key in 0..MEMO_SET_LEN {
            set.get(&key, || key * 10);
        }
        assert_eq!(*set.get(&0, || unreachable!("the key is cached")), 0);
        assert_eq!(*set.get(&MEMO_SET_LEN, || 1), 1);
        assert_eq!(*set.get(&1, || unreachable!("the key is cached")), 10);
        assert_eq!(*set.get(&0, || 2), 2);
    }
}
