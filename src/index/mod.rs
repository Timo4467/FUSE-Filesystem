//! Index layer for fast hash lookups. 
//!
//!  Provides B-Tree and hash-based indexing for efficient chunk lookup. 

pub mod btree;
pub mod hash_index;

use crate::error::Result;

pub use btree::BTree;
pub use hash_index::HashIndex;

/// Index trait for key-value lookups
pub trait Index<K, V>: Send + Sync {
    /// Insert a key-value pair
    fn insert(&mut self, key: K, value:  V) -> Result<Option<V>>;
    
    /// Get a value by key
    fn get(&self, key: &K) -> Result<Option<V>>;
    
    /// Remove a key
    fn remove(&mut self, key: &K) -> Result<Option<V>>;
    
    /// Check if key exists
    fn contains(&self, key: &K) -> Result<bool>;
    
    /// Get number of entries
    fn len(&self) -> usize;
    
    /// Check if empty
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}