//! Storage layer for the deduplicating FUSE filesystem.
//! 
//! This module provides the core storage functionality including:
//! - Content-addressable storage (Git-like)
//! - Deduplication engine
//! - Chunking strategies
//! - Metadata management
//! 
//! The storage layer is organized into shards for parallel access. 

pub mod backend;
pub mod chunk;
pub mod dedup;
pub mod metadata;

use std::sync::Arc;

use crate::cache::Cache;
use crate::compression::CompressionManager;
use crate::config::Config;
use crate::crypto::EncryptionManager;
use crate::error::Result;
use crate::utils;

pub use backend::{StorageBackend, StorageShard};
pub use chunk::{Chunk, ChunkStrategy, Chunker};
pub use dedup::{DedupEngine, DedupStats};
pub use metadata::{FileMetadata, InodeMetadata, MetadataStore};

/// Storage manager
///
/// Coordinates all storage operations including chunking, deduplication,
/// compression, and encryption.
pub struct StorageManager {
    /// Storage backend
    backend: Arc<StorageBackend>,

    /// Deduplication engine
    dedup:  Arc<DedupEngine>,

    /// Chunker for splitting files
    chunker: Arc<Chunker>,

    /// Compression manager
    compression: Arc<CompressionManager>,

    /// Encryption manager
    encryption: Arc<EncryptionManager>,

    /// Cache for data and metadata
    cache: Arc<Cache>,

    /// Metadata store
    metadata:  Arc<MetadataStore>,

    /// Configuration
    config: Config,
}

impl StorageManager {
    /// Create a new storage manager
    pub fn new(config: Config) -> Result<Self> {
        // Initialize storage backend
        let backend = Arc::new(StorageBackend::new(config.storage. clone())?);

        // Initialize deduplication engine
        let dedup = Arc::new(DedupEngine::new(Arc::clone(&backend)));

        // Initialize chunker
        let chunker = Arc::new(Chunker::new(config.dedup.clone()));

        // Initialize compression
        let compression = Arc::new(CompressionManager::new(config.compression.clone())?);

        // Initialize encryption
        let encryption = Arc::new(EncryptionManager::new(config.crypto.clone())?);

        // Initialize cache
        let cache = Arc::new(Cache::new(config.cache. clone()));

        // Initialize metadata store
        let metadata = Arc::new(MetadataStore::new(
            config.storage.path.join("metadata"),
        )?);

        Ok(Self {
            backend,
            dedup,
            chunker,
            compression,
            encryption,
            cache,
            metadata,
            config,
        })
    }

    /// Store file data
    ///
    /// Chunks, deduplicates, compresses, and encrypts the data. 
    /// Returns a list of chunk hashes.
    pub fn store(&self, data: &[u8]) -> Result<Vec<[u8; 32]>> {
        // Split into chunks
        let chunks = self. chunker.chunk(data)?;

        let mut chunk_hashes = Vec:: new();

        for chunk in chunks {
            // Check if chunk already exists (deduplication)
            let hash = chunk.hash;

            if self.dedup.exists(&hash)? {
                // Chunk already exists, just record the hash
                self.dedup.increment_refcount(&hash)?;
                chunk_hashes.push(hash);
                continue;
            }

            // Compress chunk
            let compressed = self. compression.compress(&chunk. data)?;

            // Encrypt chunk
            let encrypted = self. encryption.encrypt(&compressed)?;

            // Store in backend
            self.backend.put(&hash, &encrypted)?;

            // Update deduplication index
            self.dedup.add(&hash, encrypted.len() as u64)?;

            // Cache the original data
            self.cache.put_block(
                hash,
                crate::cache::CachedBlock:: new(chunk.data. clone()),
            );

            chunk_hashes.push(hash);
        }

        Ok(chunk_hashes)
    }

    /// Retrieve file data from chunk hashes
    pub fn retrieve(&self, chunk_hashes: &[[u8; 32]]) -> Result<Vec<u8>> {
        let mut result = Vec::new();

        for hash in chunk_hashes {
            // Check cache first
            if let Some(cached) = self.cache.get_block(hash) {
                result.extend_from_slice(&cached.data);
                continue;
            }

            // Retrieve from backend
            let encrypted = self.backend.get(hash)?;

            // Decrypt
            let compressed = self.encryption.decrypt(&encrypted)?;

            // Decompress
            let data = self.compression.decompress(&compressed)?;

            // Cache for future use
            self.cache. put_block(*hash, crate::cache::CachedBlock::new(data.clone()));

            result.extend_from_slice(&data);
        }

        Ok(result)
    }

    /// Delete file data
    ///
    /// Decrements reference counts and removes chunks with zero references.
    pub fn delete(&self, chunk_hashes: &[[u8; 32]]) -> Result<()> {
        for hash in chunk_hashes {
            self.dedup.decrement_refcount(hash)?;

            // Remove from cache
            self.cache.remove_block(hash);

            // Check if refcount reached zero
            if self.dedup.get_refcount(hash)? == 0 {
                // Remove from backend
                self.backend.delete(hash)?;

                // Remove from dedup index
                self.dedup.remove(hash)?;
            }
        }

        Ok(())
    }

    /// Get storage statistics
    pub fn stats(&self) -> StorageStats {
        let dedup_stats = self.dedup.stats();
        let cache_stats = self.cache.stats();

        StorageStats {
            total_chunks: dedup_stats.total_chunks,
            unique_chunks: dedup_stats. unique_chunks,
            logical_size: dedup_stats. logical_size,
            physical_size: dedup_stats.physical_size,
            dedup_ratio: utils::dedup_ratio(
                dedup_stats.logical_size,
                dedup_stats.physical_size,
            ),
            cache_hit_rate: self.cache.block_hit_rate(),
            cache_memory_usage: cache_stats.memory_usage. load(std::sync::atomic::Ordering:: Relaxed),
        }
    }

    /// Get metadata store
    pub fn metadata(&self) -> &Arc<MetadataStore> {
        &self.metadata
    }

    /// Flush all pending writes
    pub fn flush(&self) -> Result<()> {
        self.backend.flush()?;
        self.metadata.flush()?;
        Ok(())
    }

    /// Run garbage collection
    ///
    /// Removes unreferenced chunks and compacts storage.
    pub fn gc(&self) -> Result<GcStats> {
        let start_physical = self.dedup.stats().physical_size;

        // Find chunks with zero refcount
        let zero_refcount_chunks = self.dedup.find_zero_refcount()?;

        let mut removed_count = 0;
        let mut removed_size = 0u64;

        for hash in zero_refcount_chunks {
            if let Ok(data) = self.backend.get(&hash) {
                removed_size += data.len() as u64;
                self.backend.delete(&hash)?;
                self.dedup.remove(&hash)?;
                removed_count += 1;
            }
        }

        let end_physical = self.dedup. stats().physical_size;

        Ok(GcStats {
            removed_chunks: removed_count,
            removed_bytes: removed_size,
            reclaimed_space: start_physical. saturating_sub(end_physical),
        })
    }
}

/// Storage statistics
#[derive(Debug, Clone, Copy)]
pub struct StorageStats {
    /// Total number of chunk references
    pub total_chunks: u64,

    /// Number of unique chunks
    pub unique_chunks: u64,

    /// Logical size (sum of all chunk references)
    pub logical_size:  u64,

    /// Physical size (actual stored data)
    pub physical_size:  u64,

    /// Deduplication ratio
    pub dedup_ratio: f64,

    /// Cache hit rate
    pub cache_hit_rate: f64,

    /// Cache memory usage
    pub cache_memory_usage: u64,
}

/// Garbage collection statistics
#[derive(Debug, Clone, Copy)]
pub struct GcStats {
    /// Number of chunks removed
    pub removed_chunks: u64,

    /// Bytes removed
    pub removed_bytes: u64,

    /// Space reclaimed
    pub reclaimed_space: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn test_config() -> Config {
        let temp_dir = TempDir::new().unwrap();
        let mut config = Config::default();
        config.storage.path = temp_dir.path().to_path_buf();
        config.crypto.enabled = false; // Disable for testing
        config. compression.enabled = false;
        config
    }

    #[test]
    fn test_store_retrieve() {
        let config = test_config();
        let manager = StorageManager::new(config).unwrap();

        let data = b"Hello, World!". repeat(100);
        let hashes = manager.store(&data).unwrap();

        let retrieved = manager.retrieve(&hashes).unwrap();
        assert_eq!(retrieved, data);
    }

    #[test]
    fn test_deduplication() {
        let config = test_config();
        let manager = StorageManager::new(config).unwrap();

        let data = b"Same data". repeat(100);

        // Store twice
        let hashes1 = manager.store(&data).unwrap();
        let stats1 = manager.stats();

        let hashes2 = manager.store(&data).unwrap();
        let stats2 = manager.stats();

        assert_eq!(hashes1, hashes2);
        // Physical size should not double
        assert!(stats2.physical_size < stats1.physical_size * 2);
    }

    #[test]
    fn test_delete() {
        let config = test_config();
        let manager = StorageManager::new(config).unwrap();

        let data = b"Test data";
        let hashes = manager. store(data).unwrap();

        manager.delete(&hashes).unwrap();

        // Should not be able to retrieve after delete
        assert!(manager.retrieve(&hashes).is_err());
    }
}