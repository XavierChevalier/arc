//! Values that remember that they changed, so that no feature can forget to save.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};

/// A value saved as a whole. Any mutable access counts as a change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tracked<T> {
    value: T,
    changed: bool,
    revision: u64,
}

impl<T> Tracked<T> {
    /// A value that is already saved.
    pub const fn new(value: T) -> Self {
        Self {
            value,
            changed: false,
            revision: 0,
        }
    }

    /// Grows with every change: cheap to compare, to know whether something derived from the
    /// value is out of date.
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// A change that is not worth writing down by itself, such as the progress of a download. It
    /// is saved with the next one that is.
    pub(crate) fn update_quietly(&mut self, change: impl FnOnce(&mut T)) {
        self.revision += 1;
        change(&mut self.value);
    }

    /// Whether the value changed since the last call.
    pub(crate) fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }
}

impl<T> Deref for Tracked<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for Tracked<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.changed = true;
        self.revision += 1;
        &mut self.value
    }
}

/// Values saved one by one, such as boards.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackedMap<K, V> {
    entries: BTreeMap<K, V>,
    changed: BTreeSet<K>,
}

impl<K, V> Default for TrackedMap<K, V> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            changed: BTreeSet::new(),
        }
    }
}

impl<K: Copy + Ord, V> TrackedMap<K, V> {
    /// Values that are already saved.
    pub fn new(entries: impl IntoIterator<Item = (K, V)>) -> Self {
        Self {
            entries: entries.into_iter().collect(),
            changed: BTreeSet::new(),
        }
    }

    pub fn get(&self, key: K) -> Option<&V> {
        self.entries.get(&key)
    }

    /// Counts as a change of this entry.
    pub fn get_mut(&mut self, key: K) -> Option<&mut V> {
        let entry = self.entries.get_mut(&key)?;
        self.changed.insert(key);
        Some(entry)
    }

    /// Does not count as a change: for the part of an entry that is not saved, such as what is
    /// selected on a board.
    pub(crate) fn get_mut_unsaved(&mut self, key: K) -> Option<&mut V> {
        self.entries.get_mut(&key)
    }

    pub fn insert(&mut self, key: K, value: V) {
        self.changed.insert(key);
        self.entries.insert(key, value);
    }

    pub fn remove(&mut self, key: K) -> Option<V> {
        let removed = self.entries.remove(&key)?;
        self.changed.insert(key);
        Some(removed)
    }

    pub fn iter(&self) -> impl Iterator<Item = (K, &V)> {
        self.entries.iter().map(|(key, value)| (*key, value))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries that changed since the last call. One that is no longer there was removed.
    pub(crate) fn take_changed(&mut self) -> BTreeSet<K> {
        std::mem::take(&mut self.changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_is_not_a_change() {
        let mut value = Tracked::new(vec![1, 2]);
        assert_eq!(value.len(), 2);
        assert!(!value.take_changed());
    }

    #[test]
    fn a_change_is_reported_once() {
        let mut value = Tracked::new(vec![1]);
        value.push(2);
        assert!(value.take_changed());
        assert!(!value.take_changed());
        assert_eq!(*value, [1, 2]);
    }

    #[test]
    fn the_revision_grows_with_every_change() {
        let mut value = Tracked::new(0);
        let before = value.revision();
        *value = 1;
        *value = 2;
        assert_eq!(value.revision(), before + 2);
    }

    #[test]
    fn a_map_reports_the_entries_that_changed_and_those_that_left() {
        let mut map = TrackedMap::new([(1, "one"), (2, "two"), (3, "three")]);
        map.insert(4, "four");
        map.remove(2);
        map.remove(9);
        if let Some(entry) = map.get_mut(1) {
            *entry = "uno";
        }
        assert_eq!(map.take_changed(), BTreeSet::from([1, 2, 4]));
        assert!(map.take_changed().is_empty());
        assert_eq!(map.get(2), None);
    }
}
