//! Cache layer for the deduplicating FUSE filesystem.
//! 
//! This module provides caching for both metadata and data blocks to improve
//! performance by reducing disk I/O.  It implements an LRU (Least Recently Used)
//! eviction policy with size and entry count limits. 
//!
//! The cache is thread-safe and uses fine-grained locking for concurrent access.

pub mod lru;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use crate::config::CacheConfig;

pub use lru::LruCache;

/// Cache key type
pub type CacheKey = [u8; 32];

/// Cached data block
#[derive(Debug, Clone)]
pub struct CachedBlock {
    /// Block data
    pub data: Vec<u8>,
    
    /// Size in bytes
    pub size: usize,
    
    /// Last access timestamp
    pub last_access: u64,
    
    /// Access count
    pub access_count:  u64,
}

/// Cached metadata entry
#[derive(Debug, Clone)]
pub struct CachedMetadata {
    /// Serialized metadata
    pub data: Vec<u8>,
    
    /// Last access timestamp
    pub last_access: u64,
}

/// Multi-level cache for filesystem data
///
/// Provides separate caches for metadata and data blocks with independent
/// size limits and eviction policies.
pub struct Cache {
    /// Metadata cache (inode metadata, directory entries)
    metadata_cache: Option<Arc<LruCache<u64, CachedMetadata>>>,
    
    /// Data block cache (file content blocks)
    block_cache: Option<Arc<LruCache<CacheKey, CachedBlock>>>,
    
    /// Cache statistics
    stats: Arc<CacheStats>,
    
    /// Configuration
    config:  CacheConfig,
}

/// Cache statistics
#[derive(Debug, Default)]
pub struct CacheStats {
    /// Metadata cache hits
    pub metadata_hits: AtomicU64,
    
    /// Metadata cache misses
    pub metadata_misses: AtomicU64,
    
    /// Block cache hits
    pub block_hits: AtomicU64,
    
    /// Block cache misses
    pub block_misses:  AtomicU64,
    
    /// Total evictions
    pub evictions: AtomicU64,
    
    /// Current memory usage in bytes
    pub memory_usage:  AtomicU64,
}

impl Cache {
    /// Create a new cache with the given configuration
    pub fn new(config: CacheConfig) -> Self {
        let metadata_cache = if config.metadata_cache {
            Some(Arc::new(LruCache::new(
                config.max_entries / 2,
                config.max_size / 2,
            )))
        } else {
            None
        };

        let block_cache = if config.block_cache {
            Some(Arc::new(LruCache::new(
                config.max_entries / 2,
                config.max_size / 2,
            )))
        } else {
            None
        };

        Self {
            metadata_cache,
            block_cache,
            stats: Arc::new(CacheStats::default()),
            config,
        }
    }

    /// Get metadata from cache
    pub fn get_metadata(&self, inode: u64) -> Option<CachedMetadata> {
        if let Some(ref cache) = self.metadata_cache {
            if let Some(metadata) = cache.get(&inode) {
                self.stats.metadata_hits.fetch_add(1, Ordering:: Relaxed);
                return Some(metadata);
            }
        }
        self.stats.metadata_misses. fetch_add(1, Ordering::Relaxed);
        None
    }

    /// Put metadata into cache
    pub fn put_metadata(&self, inode:  u64, metadata: CachedMetadata) {
        if let Some(ref cache) = self.metadata_cache {
            let size = metadata.data.len();
            cache.insert(inode, metadata);
            self.stats. memory_usage.fetch_add(size as u64, Ordering:: Relaxed);
        }
    }

    /// Remove metadata from cache
    pub fn remove_metadata(&self, inode:  u64) {
        if let Some(ref cache) = self.metadata_cache {
            if let Some(metadata) = cache.remove(&inode) {
                self.stats
                    .memory_usage
                    .fetch_sub(metadata.data.len() as u64, Ordering:: Relaxed);
            }
        }
    }

    /// Get data block from cache
    pub fn get_block(&self, hash: &CacheKey) -> Option<CachedBlock> {
        if let Some(ref cache) = self.block_cache {
            if let Some(block) = cache.get(hash) {
                self.stats.block_hits.fetch_add(1, Ordering::Relaxed);
                return Some(block);
            }
        }
        self.stats.block_misses.fetch_add(1, Ordering:: Relaxed);
        None
    }

    /// Put data block into cache
    pub fn put_block(&self, hash: CacheKey, block: CachedBlock) {
        if let Some(ref cache) = self.block_cache {
            let size = block.size;
            cache.insert(hash, block);
            self.stats.memory_usage.fetch_add(size as u64, Ordering:: Relaxed);
        }
    }

    /// Remove data block from cache
    pub fn remove_block(&self, hash: &CacheKey) {
        if let Some(ref cache) = self.block_cache {
            if let Some(block) = cache.remove(hash) {
                self.stats
                    .memory_usage
                    .fetch_sub(block.size as u64, Ordering::Relaxed);
            }
        }
    }

    /// Clear all caches
    pub fn clear(&self) {
        if let Some(ref cache) = self.metadata_cache {
            cache. clear();
        }
        if let Some(ref cache) = self.block_cache {
            cache.clear();
        }
        self.stats.memory_usage.store(0, Ordering::Relaxed);
    }

    /// Get cache statistics
    pub fn stats(&self) -> CacheStats {
        CacheStats {
            metadata_hits: AtomicU64::new(self.stats.metadata_hits.load(Ordering::Relaxed)),
            metadata_misses: AtomicU64::new(self.stats.metadata_misses. load(Ordering::Relaxed)),
            block_hits: AtomicU64::new(self.stats.block_hits.load(Ordering::Relaxed)),
            block_misses: AtomicU64::new(self.stats.block_misses. load(Ordering::Relaxed)),
            evictions: AtomicU64::new(self. stats.evictions.load(Ordering::Relaxed)),
            memory_usage: AtomicU64::new(self.stats. memory_usage.load(Ordering::Relaxed)),
        }
    }

    /// Calculate metadata cache hit rate
    pub fn metadata_hit_rate(&self) -> f64 {
        let hits = self.stats.metadata_hits.load(Ordering::Relaxed);
        let misses = self.stats.metadata_misses.load(Ordering:: Relaxed);
        let total = hits + misses;
        
        if total == 0 {
            0.0
        } else {
            hits as f64 / total as f64
        }
    }

    /// Calculate block cache hit rate
    pub fn block_hit_rate(&self) -> f64 {
        let hits = self.stats.block_hits.load(Ordering::Relaxed);
        let misses = self.stats. block_misses.load(Ordering::Relaxed);
        let total = hits + misses;
        
        if total == 0 {
            0.0
        } else {
            hits as f64 / total as f64
        }
    }

    /// Get current memory usage
    pub fn memory_usage(&self) -> u64 {
        self.stats.memory_usage. load(Ordering::Relaxed)
    }
}

impl CachedBlock {
    /// Create a new cached block
    pub fn new(data: Vec<u8>) -> Self {
        let size = data.len();
        Self {
            data,
            size,
            last_access: crate::utils::current_timestamp(),
            access_count: 1,
        }
    }

    /// Update access timestamp and counter
    pub fn touch(&mut self) {
        self.last_access = crate:: utils::current_timestamp();
        self.access_count += 1;
    }
}

impl CachedMetadata {
    /// Create a new cached metadata entry
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            last_access: crate::utils:: current_timestamp(),
        }
    }

    /// Update access timestamp
    pub fn touch(&mut self) {
        self.last_access = crate::utils::current_timestamp();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> CacheConfig {
        CacheConfig {
            max_size: 1024 * 1024,
            max_entries: 100,
            ttl_seconds: 300,
            metadata_cache: true,
            block_cache: true,
        }
    }

    #[test]
    fn test_metadata_cache() {
        let cache = Cache::new(test_config());
        let metadata = CachedMetadata::new(vec![1, 2, 3, 4]);

        assert!(cache.get_metadata(1).is_none());
        
        cache.put_metadata(1, metadata.clone());
        assert!(cache.get_metadata(1).is_some());
        
        cache.remove_metadata(1);
        assert!(cache.get_metadata(1).is_none());
    }

    #[test]
    fn test_block_cache() {
        let cache = Cache::new(test_config());
        let hash = [1u8; 32];
        let block = CachedBlock::new(vec![1, 2, 3, 4, 5]);

        assert!(cache.get_block(&hash).is_none());
        
        cache.put_block(hash, block);
        assert!(cache.get_block(&hash).is_some());
        
        cache.remove_block(&hash);
        assert!(cache.get_block(&hash).is_none());
    }

    #[test]
    fn test_hit_rate() {
        let cache = Cache::new(test_config());
        
        assert_eq!(cache.metadata_hit_rate(), 0.0);
        
        let metadata = CachedMetadata::new(vec![1, 2, 3]);
        cache.put_metadata(1, metadata);
        
        cache.get_metadata(1); // hit
        cache.get_metadata(2); // miss
        
        assert_eq!(cache.metadata_hit_rate(), 0.5);
    }

    #[test]
    fn test_clear() {
        let cache = Cache::new(test_config());
        
        cache.put_metadata(1, CachedMetadata::new(vec![1, 2, 3]));
        cache.put_block([1u8; 32], CachedBlock::new(vec![4, 5, 6]));
        
        cache.clear();
        
        assert!(cache. get_metadata(1).is_none());
        assert!(cache.get_block(&[1u8; 32]).is_none());
        assert_eq!(cache.memory_usage(), 0);
    }
}