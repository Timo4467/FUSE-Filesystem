//! B-Tree index implementation. 
//!
//!  Provides ordered key-value storage with logarithmic lookup time. 

use parking_lot::RwLock;
use std::collections::BTreeMap;

use crate::error::Result;
use crate::index::Index;

/// B-Tree index
///
/// Thread-safe B-Tree implementation for ordered storage.
pub struct BTree<K, V>
where
    K: Ord + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    /// Underlying BTreeMap
    map: RwLock<BTreeMap<K, V>>,
}

impl<K, V> BTree<K, V>
where
    K: Ord + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    /// Create a new B-Tree index
    pub fn new() -> Self {
        Self {
            map: RwLock::new(BTreeMap::new()),
        }
    }

    /// Get range of entries
    pub fn range<R>(&self, range: R) -> Vec<(K, V)>
    where
        R: std:: ops::RangeBounds<K>,
    {
        let map = self.map.read();
        map.range(range)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    /// Get first entry
    pub fn first(&self) -> Option<(K, V)> {
        let map = self.map.read();
        map.iter().next().map(|(k, v)| (k.clone(), v.clone()))
    }

    /// Get last entry
    pub fn last(&self) -> Option<(K, V)> {
        let map = self.map. read();
        map.iter().next_back().map(|(k, v)| (k.clone(), v.clone()))
    }

    /// Clear all entries
    pub fn clear(&mut self) {
        let mut map = self.map.write();
        map.clear();
    }

    /// Get all keys
    pub fn keys(&self) -> Vec<K> {
        let map = self.map.read();
        map.keys().cloned().collect()
    }

    /// Get all values
    pub fn values(&self) -> Vec<V> {
        let map = self.map.read();
        map.values().cloned().collect()
    }

    /// Iterate over entries
    pub fn iter(&self) -> Vec<(K, V)> {
        let map = self.map.read();
        map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }
}

impl<K, V> Default for BTree<K, V>
where
    K: Ord + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> Index<K, V> for BTree<K, V>
where
    K: Ord + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    fn insert(&mut self, key: K, value: V) -> Result<Option<V>> {
        let mut map = self.map.write();
        Ok(map.insert(key, value))
    }

    fn get(&self, key: &K) -> Result<Option<V>> {
        let map = self.map.read();
        Ok(map.get(key).cloned())
    }

    fn remove(&mut self, key: &K) -> Result<Option<V>> {
        let mut map = self. map.write();
        Ok(map.remove(key))
    }

    fn contains(&self, key: &K) -> Result<bool> {
        let map = self.map.read();
        Ok(map.contains_key(key))
    }

    fn len(&self) -> usize {
        let map = self.map.read();
        map.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_btree_basic() {
        let mut btree = BTree::new();

        assert!(btree.insert(1, "one". to_string()).unwrap().is_none());
        assert!(btree.insert(2, "two".to_string()).unwrap().is_none());
        assert!(btree.insert(3, "three".to_string()).unwrap().is_none());

        assert_eq!(btree. len(), 3);
        assert_eq!(btree.get(&1).unwrap(), Some("one".to_string()));
        assert_eq!(btree. get(&2).unwrap(), Some("two".to_string()));
        assert_eq!(btree. get(&3).unwrap(), Some("three".to_string()));
    }

    #[test]
    fn test_btree_update() {
        let mut btree = BTree::new();

        btree.insert(1, "one".to_string()).unwrap();
        let old = btree.insert(1, "ONE".to_string()).unwrap();

        assert_eq!(old, Some("one".to_string()));
        assert_eq!(btree. get(&1).unwrap(), Some("ONE".to_string()));
    }

    #[test]
    fn test_btree_remove() {
        let mut btree = BTree::new();

        btree.insert(1, "one".to_string()).unwrap();
        assert!(btree.contains(&1).unwrap());

        let removed = btree.remove(&1).unwrap();
        assert_eq!(removed, Some("one". to_string()));
        assert!(!btree.contains(&1).unwrap());
    }

    #[test]
    fn test_btree_range() {
        let mut btree = BTree::new();

        for i in 0..10 {
            btree.insert(i, format!("value{}", i)).unwrap();
        }

        let range = btree.range(3..7);
        assert_eq!(range.len(), 4);
        assert_eq!(range[0].0, 3);
        assert_eq!(range[3].0, 6);
    }

    #[test]
    fn test_btree_first_last() {
        let mut btree = BTree::new();

        btree.insert(5, "five".to_string()).unwrap();
        btree.insert(1, "one".to_string()).unwrap();
        btree.insert(9, "nine".to_string()).unwrap();

        let first = btree.first().unwrap();
        assert_eq!(first.0, 1);

        let last = btree.last().unwrap();
        assert_eq!(last.0, 9);
    }

    #[test]
    fn test_btree_clear() {
        let mut btree = BTree::new();

        btree.insert(1, "one".to_string()).unwrap();
        btree.insert(2, "two".to_string()).unwrap();

        btree.clear();
        assert!(btree.is_empty());
    }
}