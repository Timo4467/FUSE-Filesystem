//! Content-addressable storage backend. 
//!
//!  Provides low-level storage operations with sharding for parallel access. 

use parking_lot::RwLock;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::config::StorageConfig;
use crate::error::{DedupError, Result};
use crate::utils;

/// Storage backend
///
/// Manages content-addressable storage with sharding
pub struct StorageBackend {
    /// Storage shards
    shards: Vec<Arc<StorageShard>>,

    /// Number of shards
    num_shards: usize,

    /// Base storage path
    base_path: PathBuf,

    /// Configuration
    config: StorageConfig,
}

impl StorageBackend {
    /// Create a new storage backend
    pub fn new(config:  StorageConfig) -> Result<Self> {
        let base_path = config.path.clone();

        // Create base directory
        fs::create_dir_all(&base_path)?;

        // Create shards
        let mut shards = Vec::new();
        for i in 0..config.num_shards {
            let shard_path = base_path.join(format!("shard_{:03}", i));
            shards.push(Arc::new(StorageShard::new(shard_path)?));
        }

        Ok(Self {
            shards,
            num_shards: config.num_shards,
            base_path,
            config,
        })
    }

    /// Get data by hash
    pub fn get(&self, hash: &[u8; 32]) -> Result<Vec<u8>> {
        let shard = self.get_shard(hash);
        shard.get(hash)
    }

    /// Put data with hash
    pub fn put(&self, hash: &[u8; 32], data: &[u8]) -> Result<()> {
        let shard = self. get_shard(hash);
        shard.put(hash, data)
    }

    /// Delete data by hash
    pub fn delete(&self, hash: &[u8; 32]) -> Result<()> {
        let shard = self.get_shard(hash);
        shard.delete(hash)
    }

    /// Check if hash exists
    pub fn exists(&self, hash: &[u8; 32]) -> Result<bool> {
        let shard = self.get_shard(hash);
        shard.exists(hash)
    }

    /// Flush all shards
    pub fn flush(&self) -> Result<()> {
        for shard in &self.shards {
            shard.flush()?;
        }
        Ok(())
    }

    /// Get shard for hash
    fn get_shard(&self, hash: &[u8; 32]) -> &Arc<StorageShard> {
        let shard_id = utils::shard_id(hash, self. num_shards);
        &self.shards[shard_id]
    }

    /// Get total storage size
    pub fn total_size(&self) -> Result<u64> {
        let mut total = 0u64;
        for shard in &self. shards {
            total += shard.size()?;
        }
        Ok(total)
    }
}

/// Storage shard
///
/// A single shard of the storage backend
pub struct StorageShard {
    /// Shard directory path
    path: PathBuf,

    /// Write lock for synchronization
    write_lock: RwLock<()>,
}

impl StorageShard {
    /// Create a new storage shard
    pub fn new(path: PathBuf) -> Result<Self> {
        fs::create_dir_all(&path)?;

        Ok(Self {
            path,
            write_lock: RwLock::new(()),
        })
    }

    /// Get data by hash
    pub fn get(&self, hash: &[u8; 32]) -> Result<Vec<u8>> {
        let file_path = self.hash_to_path(hash);

        let mut file = fs::File::open(&file_path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                DedupError::Storage(format!("Chunk not found: {}", hex::encode(hash)))
            } else {
                DedupError:: Io(e)
            }
        })?;

        let mut data = Vec::new();
        file.read_to_end(&mut data)?;

        Ok(data)
    }

    /// Put data with hash
    pub fn put(&self, hash: &[u8; 32], data: &[u8]) -> Result<()> {
        let _lock = self.write_lock. write();

        let file_path = self.hash_to_path(hash);

        // Create parent directories
        if let Some(parent) = file_path.parent() {
            fs::create_dir_all(parent)?;
        }

        // Write data atomically
        let temp_path = file_path.with_extension("tmp");
        let mut file = fs::File::create(&temp_path)?;
        file.write_all(data)?;
        file.sync_all()?;

        // Atomic rename
        fs::rename(&temp_path, &file_path)?;

        Ok(())
    }

    /// Delete data by hash
    pub fn delete(&self, hash: &[u8; 32]) -> Result<()> {
        let _lock = self.write_lock. write();

        let file_path = self.hash_to_path(hash);

        if file_path.exists() {
            fs::remove_file(&file_path)?;
        }

        Ok(())
    }

    /// Check if hash exists
    pub fn exists(&self, hash: &[u8; 32]) -> Result<bool> {
        let file_path = self.hash_to_path(hash);
        Ok(file_path.exists())
    }

    /// Flush (no-op, writes are already synced)
    pub fn flush(&self) -> Result<()> {
        Ok(())
    }

    /// Get shard size
    pub fn size(&self) -> Result<u64> {
        let mut total = 0u64;

        fn visit_dir(path: &Path, total: &mut u64) -> Result<()> {
            if path.is_dir() {
                for entry in fs::read_dir(path)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.is_dir() {
                        visit_dir(&path, total)?;
                    } else {
                        *total += entry.metadata()?.len();
                    }
                }
            }
            Ok(())
        }

        visit_dir(&self.path, &mut total)?;
        Ok(total)
    }

    /// Convert hash to file path
    ///
    /// Uses fan-out directory structure for better filesystem performance
    fn hash_to_path(&self, hash: &[u8; 32]) -> PathBuf {
        let hex = hex::encode(hash);

        // Fan-out:  first 2 chars as subdirectory
        let subdir = &hex[0..2];
        let filename = &hex[2.. ];

        self.path.join(subdir).join(filename)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn test_config() -> StorageConfig {
        let temp_dir = TempDir::new().unwrap();
        StorageConfig {
            path: temp_dir.path().to_path_buf(),
            max_size: 0,
            sync_writes: true,
            num_shards:  4,
        }
    }

    #[test]
    fn test_put_get() {
        let config = test_config();
        let backend = StorageBackend::new(config).unwrap();

        let data = b"Hello, World! ";
        let hash = utils::hash_data(data);

        backend.put(&hash, data).unwrap();
        let retrieved = backend.get(&hash).unwrap();

        assert_eq!(retrieved, data);
    }

    #[test]
    fn test_delete() {
        let config = test_config();
        let backend = StorageBackend::new(config).unwrap();

        let data = b"Test data";
        let hash = utils::hash_data(data);

        backend.put(&hash, data).unwrap();
        assert!(backend.exists(&hash).unwrap());

        backend.delete(&hash).unwrap();
        assert!(!backend. exists(&hash).unwrap());
    }

    #[test]
    fn test_nonexistent() {
        let config = test_config();
        let backend = StorageBackend::new(config).unwrap();

        let hash = [0u8; 32];
        assert!(backend.get(&hash).is_err());
    }

    #[test]
    fn test_sharding() {
        let config = test_config();
        let backend = StorageBackend::new(config).unwrap();

        // Store data in different shards
        for i in 0..10 {
            let data = format!("Data {}", i);
            let hash = utils::hash_data(data.as_bytes());
            backend.put(&hash, data.as_bytes()).unwrap();
        }

        // All should be retrievable
        for i in 0..10 {
            let data = format!("Data {}", i);
            let hash = utils:: hash_data(data.as_bytes());
            let retrieved = backend.get(&hash).unwrap();
            assert_eq!(retrieved, data.as_bytes());
        }
    }
}