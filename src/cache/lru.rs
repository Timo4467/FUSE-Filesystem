//!  LRU (Least Recently Used) cache implementation.
//!
//!  This module provides a thread-safe LRU cache with size and entry count limits.
//! When the cache is full, the least recently used entries are evicted.

use dashmap::DashMap;
use parking_lot:: Mutex;
use std::collections::VecDeque;
use std:: hash:: Hash;
use std::sync:: atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

/// LRU cache entry
struct CacheEntry<V> {
    value: V,
    size: usize,
    access_time: u64,
}

/// Thread-safe LRU cache
///
/// Evicts least recently used entries when capacity is reached.
/// Uses DashMap for concurrent access and a separate LRU tracking structure.
pub struct LruCache<K, V>
where
    K: Eq + Hash + Clone,
{
    /// Cache storage
    map: DashMap<K, Arc<CacheEntry<V>>>,
    
    /// LRU queue (stores keys in access order)
    lru_queue: Mutex<VecDeque<K>>,
    
    /// Maximum number of entries
    max_entries: usize,
    
    /// Maximum total size in bytes
    max_size: u64,
    
    /// Current number of entries
    current_entries: AtomicUsize,
    
    /// Current total size in bytes
    current_size: AtomicU64,
    
    /// Access counter for ordering
    access_counter: AtomicU64,
}

impl<K, V> LruCache<K, V>
where
    K: Eq + Hash + Clone,
    V: Clone,
{
    /// Create a new LRU cache
    pub fn new(max_entries: usize, max_size:  u64) -> Self {
        Self {
            map: DashMap::new(),
            lru_queue: Mutex::new(VecDeque::new()),
            max_entries,
            max_size,
            current_entries: AtomicUsize::new(0),
            current_size: AtomicU64::new(0),
            access_counter: AtomicU64::new(0),
        }
    }

    /// Get a value from the cache
    pub fn get(&self, key: &K) -> Option<V> {
        if let Some(entry_ref) = self.map.get(key) {
            let entry = entry_ref.value().clone();
            
            // Update access time in LRU queue
            self.touch(key);
            
            Some(entry. value.clone())
        } else {
            None
        }
    }

    /// Insert a value into the cache
    pub fn insert(&self, key: K, value: V) -> Option<V> {
        let size = std::mem::size_of::<V>();
        let access_time = self.access_counter.fetch_add(1, Ordering::SeqCst);
        
        let entry = Arc::new(CacheEntry {
            value,
            size,
            access_time,
        });

        // Check if we need to evict entries
        self.ensure_capacity(size);

        // Insert new entry
        let old_entry = self.map.insert(key. clone(), entry);
        
        if old_entry.is_none() {
            self.current_entries.fetch_add(1, Ordering::SeqCst);
            self.current_size.fetch_add(size as u64, Ordering::SeqCst);
            
            // Add to LRU queue
            let mut queue = self.lru_queue.lock();
            queue. push_back(key);
        } else {
            // Update position in LRU queue
            self.touch(&key);
        }

        old_entry.map(|e| e.value. clone())
    }

    /// Remove a value from the cache
    pub fn remove(&self, key: &K) -> Option<V> {
        if let Some((_, entry)) = self.map.remove(key) {
            self.current_entries.fetch_sub(1, Ordering::SeqCst);
            self.current_size.fetch_sub(entry.size as u64, Ordering::SeqCst);
            
            // Remove from LRU queue
            let mut queue = self.lru_queue.lock();
            if let Some(pos) = queue.iter().position(|k| k == key) {
                queue. remove(pos);
            }
            
            Some(entry.value.clone())
        } else {
            None
        }
    }

    /// Clear the cache
    pub fn clear(&self) {
        self.map.clear();
        self.lru_queue.lock().clear();
        self.current_entries. store(0, Ordering::SeqCst);
        self.current_size.store(0, Ordering::SeqCst);
    }

    /// Get current number of entries
    pub fn len(&self) -> usize {
        self.current_entries.load(Ordering:: SeqCst)
    }

    /// Check if cache is empty
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Get current size in bytes
    pub fn size(&self) -> u64 {
        self.current_size.load(Ordering::SeqCst)
    }

    /// Update access time for a key
    fn touch(&self, key: &K) {
        let mut queue = self.lru_queue.lock();
        
        // Remove key from current position
        if let Some(pos) = queue.iter().position(|k| k == key) {
            queue.remove(pos);
        }
        
        // Add to back (most recently used)
        queue.push_back(key.clone());
    }

    /// Ensure cache has capacity for new entry
    fn ensure_capacity(&self, needed_size: usize) {
        // Evict entries until we have enough space
        while self.needs_eviction(needed_size) {
            if ! self.evict_one() {
                break;
            }
        }
    }

    /// Check if eviction is needed
    fn needs_eviction(&self, needed_size: usize) -> bool {
        let current_entries = self.current_entries.load(Ordering::SeqCst);
        let current_size = self.current_size.load(Ordering::SeqCst);
        
        current_entries >= self.max_entries
            || current_size + needed_size as u64 > self.max_size
    }

    /// Evict least recently used entry
    fn evict_one(&self) -> bool {
        let key = {
            let mut queue = self. lru_queue.lock();
            queue.pop_front()
        };

        if let Some(key) = key {
            self.remove(&key);
            true
        } else {
            false
        }
    }

    /// Get keys in LRU order (oldest to newest)
    pub fn keys_lru(&self) -> Vec<K> {
        let queue = self.lru_queue. lock();
        queue.iter().cloned().collect()
    }

    /// Get cache statistics
    pub fn stats(&self) -> LruStats {
        LruStats {
            entries: self.len(),
            size: self.size(),
            max_entries: self.max_entries,
            max_size: self.max_size,
        }
    }
}

/// LRU cache statistics
#[derive(Debug, Clone, Copy)]
pub struct LruStats {
    pub entries: usize,
    pub size: u64,
    pub max_entries: usize,
    pub max_size: u64,
}

impl LruStats {
    /// Get fill percentage (0.0 - 1.0) based on entry count
    pub fn entry_fill_rate(&self) -> f64 {
        if self.max_entries == 0 {
            0.0
        } else {
            self.entries as f64 / self.max_entries as f64
        }
    }

    /// Get fill percentage (0.0 - 1.0) based on size
    pub fn size_fill_rate(&self) -> f64 {
        if self.max_size == 0 {
            0.0
        } else {
            self.size as f64 / self.max_size as f64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_operations() {
        let cache:  LruCache<u32, String> = LruCache::new(10, 1024);

        assert!(cache.is_empty());
        assert_eq!(cache.len(), 0);

        cache.insert(1, "one". to_string());
        cache.insert(2, "two". to_string());

        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&1), Some("one".to_string()));
        assert_eq!(cache. get(&2), Some("two".to_string()));
        assert_eq!(cache.get(&3), None);
    }

    #[test]
    fn test_eviction_by_count() {
        let cache: LruCache<u32, String> = LruCache::new(3, 1024 * 1024);

        cache.insert(1, "one". to_string());
        cache.insert(2, "two".to_string());
        cache.insert(3, "three".to_string());
        assert_eq!(cache.len(), 3);

        // This should evict key 1 (least recently used)
        cache.insert(4, "four".to_string());
        assert_eq!(cache.len(), 3);
        assert_eq!(cache.get(&1), None);
        assert!(cache.get(&4).is_some());
    }

    #[test]
    fn test_lru_order() {
        let cache: LruCache<u32, String> = LruCache::new(3, 1024 * 1024);

        cache.insert(1, "one".to_string());
        cache.insert(2, "two".to_string());
        cache.insert(3, "three".to_string());

        // Access key 1, making it most recently used
        cache. get(&1);

        // Insert new key, should evict key 2 (now least recently used)
        cache.insert(4, "four".to_string());

        assert!(cache.get(&1).is_some());
        assert_eq!(cache.get(&2), None);
        assert!(cache.get(&3).is_some());
        assert!(cache.get(&4).is_some());
    }

    #[test]
    fn test_remove() {
        let cache: LruCache<u32, String> = LruCache::new(10, 1024);

        cache.insert(1, "one". to_string());
        cache.insert(2, "two".to_string());

        assert_eq!(cache.remove(&1), Some("one".to_string()));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache. get(&1), None);
    }

    #[test]
    fn test_clear() {
        let cache: LruCache<u32, String> = LruCache::new(10, 1024);

        cache.insert(1, "one".to_string());
        cache.insert(2, "two".to_string());
        assert_eq!(cache.len(), 2);

        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.get(&1), None);
    }

    #[test]
    fn test_update_existing() {
        let cache: LruCache<u32, String> = LruCache::new(10, 1024);

        cache.insert(1, "one". to_string());
        cache.insert(1, "ONE".to_string());

        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&1), Some("ONE".to_string()));
    }

    #[test]
    fn test_keys_lru() {
        let cache: LruCache<u32, String> = LruCache:: new(10, 1024);

        cache.insert(1, "one".to_string());
        cache.insert(2, "two".to_string());
        cache.insert(3, "three".to_string());

        // Access key 1 to move it to end
        cache.get(&1);

        let keys = cache.keys_lru();
        assert_eq!(keys, vec![2, 3, 1]);
    }

    #[test]
    fn test_stats() {
        let cache: LruCache<u32, String> = LruCache::new(10, 1024);

        cache.insert(1, "one".to_string());
        cache.insert(2, "two".to_string());

        let stats = cache. stats();
        assert_eq!(stats.entries, 2);
        assert_eq!(stats.max_entries, 10);
        assert!(stats.entry_fill_rate() > 0.0);
        assert!(stats.entry_fill_rate() < 1.0);
    }

    #[test]
    #[test]
    fn test_concurrent_access() {
        use std::thread;

        let cache: Arc<LruCache<u32, String>> = Arc::new(LruCache::new(100, 1024 * 1024));
        let mut handles = vec![];

        for i in 0..10 {
            let cache_clone = Arc::clone(&cache);
            let handle = thread::spawn(move || {
                for j in 0..100 {
                    cache_clone.insert(i * 100 + j, format!("value_{}", j));
                }
            });
            handles.push(handle);
        }

        for handle in handles {
            handle.join().unwrap();
        }

        assert!(cache.len() <= 100);
    }
}