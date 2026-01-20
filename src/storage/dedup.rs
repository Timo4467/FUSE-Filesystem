//! Deduplication engine for tracking chunk references. 

use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use crate::error::{DedupError, Result};
use crate::storage::StorageBackend;

/// Reference count entry
#[derive(Debug, Clone, Serialize, Deserialize)]
struct RefCountEntry {
    /// Number of references
    refcount: u64,

    /// Physical size in bytes
    physical_size: u64,
}

/// Deduplication engine
pub struct DedupEngine {
    /// Reference count map (hash -> refcount)
    refcounts: DashMap<[u8; 32], RefCountEntry>,

    /// Statistics
    stats: Arc<DedupStats>,

    /// Storage backend
    backend:  Arc<StorageBackend>,
}

impl DedupEngine {
    /// Create a new deduplication engine
    pub fn new(backend: Arc<StorageBackend>) -> Self {
        Self {
            refcounts: DashMap::new(),
            stats: Arc::new(DedupStats::default()),
            backend,
        }
    }

    /// Check if chunk exists
    pub fn exists(&self, hash: &[u8; 32]) -> Result<bool> {
        Ok(self.refcounts.contains_key(hash))
    }

    /// Add a new chunk
    pub fn add(&self, hash: &[u8; 32], physical_size: u64) -> Result<()> {
        self.refcounts.insert(
            *hash,
            RefCountEntry {
                refcount: 1,
                physical_size,
            },
        );

        self.stats.unique_chunks.fetch_add(1, Ordering:: Relaxed);
        self.stats.total_chunks.fetch_add(1, Ordering::Relaxed);
        self.stats
            .physical_size
            .fetch_add(physical_size, Ordering::Relaxed);
        self.stats
            .logical_size
            .fetch_add(physical_size, Ordering:: Relaxed);

        Ok(())
    }

    /// Increment reference count
    pub fn increment_refcount(&self, hash: &[u8; 32]) -> Result<()> {
        if let Some(mut entry) = self.refcounts.get_mut(hash) {
            entry.refcount += 1;
            self.stats.total_chunks.fetch_add(1, Ordering::Relaxed);
            self.stats
                .logical_size
                .fetch_add(entry.physical_size, Ordering::Relaxed);
            Ok(())
        } else {
            Err(DedupError::Storage(format!(
                "Chunk not found:  {}",
                hex::encode(hash)
            )))
        }
    }

    /// Decrement reference count
    pub fn decrement_refcount(&self, hash: &[u8; 32]) -> Result<()> {
        if let Some(mut entry) = self.refcounts.get_mut(hash) {
            if entry.refcount > 0 {
                entry.refcount -= 1;
                self. stats.total_chunks.fetch_sub(1, Ordering::Relaxed);
                self.stats
                    .logical_size
                    .fetch_sub(entry. physical_size, Ordering:: Relaxed);
            }
            Ok(())
        } else {
            Err(DedupError::Storage(format!(
                "Chunk not found:  {}",
                hex::encode(hash)
            )))
        }
    }

    /// Get reference count
    pub fn get_refcount(&self, hash: &[u8; 32]) -> Result<u64> {
        if let Some(entry) = self.refcounts.get(hash) {
            Ok(entry.refcount)
        } else {
            Ok(0)
        }
    }

    /// Remove chunk (should only be called when refcount == 0)
    pub fn remove(&self, hash: &[u8; 32]) -> Result<()> {
        if let Some((_, entry)) = self.refcounts.remove(hash) {
            self.stats.unique_chunks.fetch_sub(1, Ordering::Relaxed);
            self.stats
                .physical_size
                .fetch_sub(entry.physical_size, Ordering::Relaxed);
            Ok(())
        } else {
            Ok(())
        }
    }

    /// Find all chunks with zero refcount
    pub fn find_zero_refcount(&self) -> Result<Vec<[u8; 32]>> {
        let mut result = Vec::new();

        for entry in self.refcounts.iter() {
            if entry.value().refcount == 0 {
                result.push(*entry.key());
            }
        }

        Ok(result)
    }

    /// Get statistics
    pub fn stats(&self) -> DedupStatsSnapshot {
        DedupStatsSnapshot {
            total_chunks: self.stats.total_chunks.load(Ordering:: Relaxed),
            unique_chunks: self.stats.unique_chunks.load(Ordering:: Relaxed),
            logical_size: self.stats.logical_size.load(Ordering:: Relaxed),
            physical_size: self.stats.physical_size.load(Ordering:: Relaxed),
        }
    }
}

/// Deduplication statistics
#[derive(Debug, Default)]
pub struct DedupStats {
    /// Total number of chunk references
    pub total_chunks: AtomicU64,

    /// Number of unique chunks
    pub unique_chunks:  AtomicU64,

    /// Logical size (sum of all references)
    pub logical_size:  AtomicU64,

    /// Physical size (actual stored)
    pub physical_size: AtomicU64,
}

/// Snapshot of dedup statistics
#[derive(Debug, Clone, Copy)]
pub struct DedupStatsSnapshot {
    pub total_chunks: u64,
    pub unique_chunks: u64,
    pub logical_size:  u64,
    pub physical_size: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use crate::config::StorageConfig;

    fn test_backend() -> Arc<StorageBackend> {
        let temp_dir = TempDir::new().unwrap();
        let config = StorageConfig {
            path: temp_dir.path().to_path_buf(),
            max_size: 0,
            sync_writes: true,
            num_shards: 4,
        };
        Arc::new(StorageBackend::new(config).unwrap())
    }

    #[test]
    fn test_add_increment() {
        let backend = test_backend();
        let engine = DedupEngine::new(backend);
        let hash = [1u8; 32];

        engine.add(&hash, 100).unwrap();
        assert_eq!(engine.get_refcount(&hash).unwrap(), 1);

        engine.increment_refcount(&hash).unwrap();
        assert_eq!(engine.get_refcount(&hash).unwrap(), 2);
    }

    #[test]
    fn test_decrement_remove() {
        let backend = test_backend();
        let engine = DedupEngine::new(backend);
        let hash = [2u8; 32];

        engine.add(&hash, 100).unwrap();
        engine.decrement_refcount(&hash).unwrap();
        assert_eq!(engine.get_refcount(&hash).unwrap(), 0);

        engine.remove(&hash).unwrap();
        assert!(!engine.exists(&hash).unwrap());
    }

    #[test]
    fn test_stats() {
        let backend = test_backend();
        let engine = DedupEngine::new(backend);

        engine.add(&[1u8; 32], 100).unwrap();
        engine.add(&[2u8; 32], 200).unwrap();

        let stats = engine.stats();
        assert_eq!(stats. total_chunks, 2);
        assert_eq!(stats.unique_chunks, 2);
        assert_eq!(stats.physical_size, 300);
    }
}