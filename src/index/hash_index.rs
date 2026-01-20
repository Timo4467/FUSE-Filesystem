//! Hash-based index implementation. 
//!
//! Provides constant-time lookups using hash tables.

use dashmap::DashMap;
use std::hash:: Hash;

use crate::error::Result;
use crate::index::Index;

/// Hash index
///
/// Thread-safe hash table for constant-time lookups.
pub struct HashIndex<K, V>
where
    K: Eq + Hash + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    /// Underlying DashMap
    map: DashMap<K, V>,
}

impl<K, V> HashIndex<K, V>
where
    K: Eq + Hash + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    /// Create a new hash index
    pub fn new() -> Self {
        Self {
            map:  DashMap::new(),
        }
    }

    /// Create with capacity
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            map:  DashMap::with_capacity(capacity),
        }
    }

    /// Clear all entries
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Get all keys
    pub fn keys(&self) -> Vec<K> {
        self.map.iter().map(|e| e.key().clone()).collect()
    }

    /// Get all values
    pub fn values(&self) -> Vec<V> {
        self.map.iter().map(|e| e.value().clone()).collect()
    }

    /// Iterate over entries
    pub fn iter(&self) -> Vec<(K, V)> {
        self.map
            .iter()
            .map(|e| (e.key().clone(), e.value().clone()))
            .collect()
    }

    /// Shrink to fit
    pub fn shrink_to_fit(&mut self) {
        self.map.shrink_to_fit();
    }

    /// Get capacity
    pub fn capacity(&self) -> usize {
        self. map.capacity()
    }
}

impl<K, V> Default for HashIndex<K, V>
where
    K: Eq + Hash + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> Index<K, V> for HashIndex<K, V>
where
    K: Eq + Hash + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    fn insert(&mut self, key: K, value: V) -> Result<Option<V>> {
        Ok(self.map.insert(key, value))
    }

    fn get(&self, key: &K) -> Result<Option<V>> {
        Ok(self. map.get(key).map(|e| e.value().clone()))
    }

    fn remove(&mut self, key:  &K) -> Result<Option<V>> {
        Ok(self.map.remove(key).map(|(_, v)| v))
    }

    fn contains(&self, key: &K) -> Result<bool> {
        Ok(self.map.contains_key(key))
    }

    fn len(&self) -> usize {
        self.map.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_index_basic() {
        let mut index = HashIndex::new();

        assert!(index.insert(1, "one". to_string()).unwrap().is_none());
        assert!(index.insert(2, "two". to_string()).unwrap().is_none());
        assert!(index.insert(3, "three". to_string()).unwrap().is_none());

        assert_eq!(index.len(), 3);
        assert_eq!(index. get(&1).unwrap(), Some("one". to_string()));
        assert_eq!(index.get(&2).unwrap(), Some("two".to_string()));
        assert_eq!(index.get(&3).unwrap(), Some("three".to_string()));
    }

    #[test]
    fn test_hash_index_update() {
        let mut index = HashIndex:: new();

        index.insert(1, "one".to_string()).unwrap();
        let old = index.insert(1, "ONE".to_string()).unwrap();

        assert_eq!(old, Some("one".to_string()));
        assert_eq!(index.get(&1).unwrap(), Some("ONE".to_string()));
    }

    #[test]
    fn test_hash_index_remove() {
        let mut index = HashIndex::new();

        index.insert(1, "one".to_string()).unwrap();
        assert!(index.contains(&1).unwrap());

        let removed = index.remove(&1).unwrap();
        assert_eq!(removed, Some("one".to_string()));
        assert!(!index.contains(&1).unwrap());
    }

    #[test]
    fn test_hash_index_clear() {
        let mut index = HashIndex::new();

        index.insert(1, "one". to_string()).unwrap();
        index.insert(2, "two".to_string()).unwrap();

        index.clear();
        assert!(index.is_empty());
    }

    #[test]
    fn test_hash_index_with_capacity() {
        let index = HashIndex::<i32, String>::with_capacity(100);
        assert!(index.capacity() >= 100);
    }
}